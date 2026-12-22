using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Animation;
using wotool.Entity;
using wotool.Pages;
using wotool.Util;
using WinRT.Interop;
namespace wotool.Views;
/// <summary>
///     设置窗口，左侧 NavigationView 对应原来 Wpf.Ui 的 NavigationFluent
/// </summary>
public sealed partial class SettingWindow : Window
{
    public SettingWindow()
    {
        InitializeComponent();
        Title = Strings.Setting_Title;
        AppTitleTextBlock.Text = Strings.Setting_Title;
        WorkspaceLabelTextBlock.Text = Strings.Setting_Workspace;
        PreferencesTextBlock.Text = Strings.Setting_Preferences;
        PreferencesDescriptionTextBlock.Text = Strings.Setting_PreferencesDescription;
        CommonNavText.Text = Strings.Setting_Common;
        OcrNavText.Text = Strings.Setting_OCR;
        TranslateNavText.Text = Strings.Setting_MachineTranslate;
        HotkeyNavText.Text = Strings.Setting_GlobalHotkey;
        AboutNavText.Text = Strings.Setting_about;
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        var handle = WindowNative.GetWindowHandle(this);
        var scale = ScreenshotHelper.GetScaleFactor(handle);
        var display = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(
            System.Math.Min((int)(1000 * scale), display.WorkArea.Width),
            System.Math.Min((int)(760 * scale), display.WorkArea.Height)));
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.IsResizable = true;
        }
        CenterOnScreen();
        RootNavigation.SelectedItem = CommonNavItem;
        Closed += (_, _) =>
        {
            GlobalConfig.SaveConfig();
            Utils.FlushMemory();
        };
    }
    private void CenterOnScreen()
    {
        var display = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary);
        var work = display.WorkArea;
        var size = AppWindow.Size;
        AppWindow.Move(new Windows.Graphics.PointInt32(
            work.X + (work.Width - size.Width) / 2,
            work.Y + (work.Height - size.Height) / 2));
    }
    private void RootNavigation_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (args.SelectedItem is NavigationViewItem { Tag: string tag }) Navigate(tag);
    }
    private void RootNavigation_DisplayModeChanged(NavigationView sender, NavigationViewDisplayModeChangedEventArgs args)
    {
        var expanded = args.DisplayMode == NavigationViewDisplayMode.Expanded;
        if (NavigationHeader != null)
            NavigationHeader.Visibility = expanded ? Visibility.Visible : Visibility.Collapsed;
        sender.IsPaneToggleButtonVisible = !expanded;
    }
    private void Navigate(string tag)
    {
        var transition = new EntranceNavigationTransitionInfo();
        switch (tag)
        {
            case "common":
                RootFrame.Navigate(typeof(CommonPage), null, transition);
                break;
            case "ocr":
                RootFrame.Navigate(typeof(OcrPage), null, transition);
                break;
            case "translate":
                RootFrame.Navigate(typeof(MachineTranslatePage), null, transition);
                break;
            case "hotkey":
                RootFrame.Navigate(typeof(GlobalHotkeyPage), null, transition);
                break;
            case "about":
                RootFrame.Navigate(typeof(AboutPage), null, transition);
                break;
        }
    }
    /// <summary>
    ///     语言切换后重建整窗文案
    /// </summary>
    public void Reload()
    {
        Title = Strings.Setting_Title;
        AppTitleTextBlock.Text = Strings.Setting_Title;
        WorkspaceLabelTextBlock.Text = Strings.Setting_Workspace;
        PreferencesTextBlock.Text = Strings.Setting_Preferences;
        PreferencesDescriptionTextBlock.Text = Strings.Setting_PreferencesDescription;
        CommonNavText.Text = Strings.Setting_Common;
        OcrNavText.Text = Strings.Setting_OCR;
        TranslateNavText.Text = Strings.Setting_MachineTranslate;
        HotkeyNavText.Text = Strings.Setting_GlobalHotkey;
        AboutNavText.Text = Strings.Setting_about;
        Navigate((RootNavigation.SelectedItem as NavigationViewItem)?.Tag as string ?? "common");
    }
}
