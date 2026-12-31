use std::{
    fs,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use ashpd::desktop::{ResponseError, screenshot::Screenshot};
use cpui::Bitmap;
use x11rb::{
    CURRENT_TIME,
    connection::Connection,
    image::{Image as XImage, PixelLayout},
    protocol::{Event, randr::ConnectionExt as _, xproto::*},
    rust_connection::RustConnection,
};

use super::{Action, dispatch, message};
use crate::desktop::Image;

static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn start() -> Result<()> {
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    thread::Builder::new()
        .name("capture".into())
        .spawn(|| {
            let result = if super::wayland() {
                futures_lite::future::block_on(portal())
            } else {
                x11()
            };
            ACTIVE.store(false, Ordering::Release);
            match result {
                Ok(Some(image)) => dispatch(Action::Captured(image)),
                Ok(None) => (),
                Err(e) => message(&format!("{e:#}")),
            }
        })
        .inspect_err(|_| ACTIVE.store(false, Ordering::Release))?;
    Ok(())
}

async fn portal() -> Result<Option<Image>> {
    let request = Screenshot::request()
        .interactive(true)
        .send()
        .await
        .context("Cannot open the desktop screenshot portal")?;
    let response = match request.response() {
        Err(ashpd::Error::Response(ResponseError::Cancelled)) => return Ok(None),
        response => response?,
    };
    let path = response
        .uri()
        .to_file_path()
        .ok()
        .context("Invalid screenshot URI")?;
    let bitmap = Bitmap::from_png(&fs::read(path)?)?;
    let (width, height) = bitmap.size();
    let mut bgra = bitmap.rgba().to_vec();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok(Some(Image {
        bgra,
        width: width.try_into()?,
        height: height.try_into()?,
    }))
}

fn monitor(conn: &RustConnection, screen: &Screen) -> Result<Rectangle> {
    let pointer = conn.query_pointer(screen.root)?.reply()?;
    if let Ok(request) = conn.randr_get_monitors(screen.root, true)
        && let Ok(reply) = request.reply()
    {
        for m in reply.monitors {
            let dx = i32::from(pointer.root_x) - i32::from(m.x);
            let dy = i32::from(pointer.root_y) - i32::from(m.y);
            if (0..i32::from(m.width)).contains(&dx) && (0..i32::from(m.height)).contains(&dy) {
                return Ok(Rectangle {
                    x: m.x,
                    y: m.y,
                    width: m.width,
                    height: m.height,
                });
            }
        }
    }
    Ok(Rectangle {
        x: 0,
        y: 0,
        width: screen.width_in_pixels,
        height: screen.height_in_pixels,
    })
}

fn x11() -> Result<Option<Image>> {
    // The connection owns the overlay, frozen pixmap, cursor and grabs. Closing it on any
    // return path releases all of them, including cancellation and protocol errors.
    let (conn, index) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[index];
    let area = monitor(&conn, screen)?;
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == screen.root_visual)
        .context("Missing screen visual")?;
    let layout = PixelLayout::from_visual_type(*visual)?;
    let frozen = conn.generate_id()?;
    let frame = conn.generate_id()?;
    let gc = conn.generate_id()?;
    for pixmap in [frozen, frame] {
        conn.create_pixmap(
            screen.root_depth,
            pixmap,
            screen.root,
            area.width,
            area.height,
        )?
        .check()?;
    }
    conn.create_gc(
        gc,
        frozen,
        &CreateGCAux::new()
            .subwindow_mode(SubwindowMode::INCLUDE_INFERIORS)
            .graphics_exposures(0)
            .line_width(2)
            .foreground(layout.encode((0, 0x9999, 0xffff))),
    )?;
    conn.copy_area(
        screen.root,
        frozen,
        gc,
        area.x,
        area.y,
        0,
        0,
        area.width,
        area.height,
    )?
    .check()?;

    let font = conn.generate_id()?;
    let cursor = conn.generate_id()?;
    conn.open_font(font, b"cursor")?;
    // XC_crosshair and its mask in the standard X cursor font.
    conn.create_glyph_cursor(cursor, font, font, 34, 35, 0, 0, 0, 65535, 65535, 65535)?;
    let window = conn.generate_id()?;
    let mouse = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::BUTTON1_MOTION;
    conn.create_window(
        screen.root_depth,
        window,
        screen.root,
        area.x,
        area.y,
        area.width,
        area.height,
        0,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &CreateWindowAux::new()
            .override_redirect(1)
            .background_pixmap(frozen)
            .event_mask(mouse | EventMask::KEY_PRESS),
    )?
    .check()?;
    conn.map_window(window)?;
    let pointer = conn
        .grab_pointer(
            false,
            window,
            mouse,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            window,
            cursor,
            CURRENT_TIME,
        )?
        .reply()?;
    ensure!(pointer.status == GrabStatus::SUCCESS, "Pointer is busy");
    // F4 may still be held by the passive global grab when the overlay opens.
    for attempt in 0..=50 {
        let keyboard = conn
            .grab_keyboard(
                false,
                window,
                CURRENT_TIME,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )?
            .reply()?;
        if keyboard.status == GrabStatus::SUCCESS {
            break;
        }
        ensure!(attempt < 50, "Keyboard is busy");
        thread::sleep(Duration::from_millis(20));
    }
    let Some(rect) = select(&conn, window, gc, frozen, frame)? else {
        return Ok(None);
    };
    let (pixels, _) = XImage::get(&conn, frozen, rect.x, rect.y, rect.width, rect.height)?;
    drop(conn);
    let mut bgra = Vec::with_capacity(usize::from(rect.width) * usize::from(rect.height) * 4);
    for y in 0..rect.height {
        for x in 0..rect.width {
            let (r, g, b) = layout.decode(pixels.get_pixel(x, y));
            bgra.extend_from_slice(&[(b >> 8) as u8, (g >> 8) as u8, (r >> 8) as u8, 255]);
        }
    }
    Ok(Some(Image {
        bgra,
        width: rect.width,
        height: rect.height,
    }))
}

fn selection((x, y): (i16, i16), end_x: i16, end_y: i16) -> Rectangle {
    Rectangle {
        x: x.min(end_x),
        y: y.min(end_y),
        width: x.abs_diff(end_x),
        height: y.abs_diff(end_y),
    }
}

fn select(
    conn: &RustConnection,
    window: Window,
    gc: Gcontext,
    frozen: Pixmap,
    frame: Pixmap,
) -> Result<Option<Rectangle>> {
    let mut drag = None;
    loop {
        match conn.wait_for_event()? {
            Event::KeyPress(e) => {
                let mapping = conn.get_keyboard_mapping(e.detail, 1)?.reply()?;
                if mapping.keysyms.first() == Some(&0xff1b) {
                    return Ok(None);
                }
            }
            Event::ButtonPress(e) if e.detail == 3 => return Ok(None),
            Event::ButtonPress(e) if e.detail == 1 => {
                let start = (e.event_x, e.event_y);
                drag = Some((start, start));
            }
            Event::MotionNotify(e) => {
                if let Some((start, (last_x, last_y))) = drag {
                    let rect = selection(start, e.event_x, e.event_y);
                    // Include both outlines and the one-pixel overhang of the two-pixel stroke.
                    let x = rect.x.min(last_x).saturating_sub(1);
                    let y = rect.y.min(last_y).saturating_sub(1);
                    let width = x.abs_diff(start.0.max(last_x).max(e.event_x)) + 1;
                    let height = y.abs_diff(start.1.max(last_y).max(e.event_y)) + 1;
                    conn.copy_area(frozen, frame, gc, x, y, x, y, width, height)?;
                    conn.poly_rectangle(frame, gc, &[rect])?;
                    conn.copy_area(frame, window, gc, x, y, x, y, width, height)?;
                    conn.flush()?;
                    drag = Some((start, (e.event_x, e.event_y)));
                }
            }
            Event::ButtonRelease(e) if e.detail == 1 => {
                if let Some((start, _)) = drag {
                    let rect = selection(start, e.event_x, e.event_y);
                    return Ok((rect.width > 0 && rect.height > 0).then_some(rect));
                }
            }
            Event::Error(error) => anyhow::bail!("X11: {error:?}"),
            _ => (),
        }
    }
}

#[test]
fn drag_direction_does_not_change_crop() {
    for rect in [selection((140, 100), 20, 30), selection((20, 100), 140, 30)] {
        assert_eq!((rect.x, rect.y, rect.width, rect.height), (20, 30, 120, 70));
    }
}
