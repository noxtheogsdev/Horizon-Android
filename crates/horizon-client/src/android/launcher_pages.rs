use super::*;
use crate::catalog::SettingsCategory;
use horizon_client::{
    gfx::Renderer,
    osk::Output,
    ui_theme::{Icon, color},
};
use std::sync::atomic::Ordering;
use winit::{
    event::{KeyEvent, Touch},
    keyboard::{KeyCode, PhysicalKey},
};

thread_local! {
    static ACTIVE_SLIDER_DRAG: std::cell::Cell<Option<(Action, f32, f32)>> = const { std::cell::Cell::new(None) };
    static SLIDER_TRACK_TARGETS: std::cell::RefCell<Vec<([f32; 4], Action, f32, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A server icon's own size in pixels: the status ping's favicon is a 64x64
/// PNG, the same size vanilla's server list uploads.
const SERVER_ICON_SIZE: u32 = 64;

/// Centralized dynamic theme accessors backed by `horizon_client::ui_theme::active_theme()`.
#[inline]
fn my3_bg() -> u32 {
    horizon_client::ui_theme::active_theme().bg_solid
}
#[inline]
fn my3_surface() -> u32 {
    horizon_client::ui_theme::active_theme().surface
}
#[inline]
fn my3_card_bg() -> u32 {
    horizon_client::ui_theme::active_theme().surface_dim
}
#[inline]
fn my3_card_border() -> u32 {
    color::with_alpha(horizon_client::ui_theme::active_theme().border, 0.78)
}
#[inline]
fn my3_surface_high() -> u32 {
    horizon_client::ui_theme::active_theme().surface_bright
}
#[inline]
fn my3_border() -> u32 {
    color::with_alpha(horizon_client::ui_theme::active_theme().border, 0.88)
}
#[inline]
fn mc_diamond_accent() -> u32 {
    color::hex(0x38BDF8, 255)
}
#[inline]
fn mc_diamond_soft() -> u32 {
    color::hex(0x0E2C3E, 242)
}
#[inline]
fn my3_nav_active() -> u32 {
    horizon_client::ui_theme::active_theme().surface_selected
}
#[inline]
fn my3_accent() -> u32 {
    horizon_client::ui_theme::active_theme().accent
}
#[inline]
fn my3_accent_soft() -> u32 {
    horizon_client::ui_theme::active_theme().accent_soft
}
#[inline]
fn my3_on_accent() -> u32 {
    horizon_client::ui_theme::active_theme().on_accent
}
#[inline]
fn my3_pause_bg() -> u32 {
    horizon_client::ui_theme::active_theme().surface_bright
}
#[inline]
fn my3_cancel_bg() -> u32 {
    color::with_alpha(horizon_client::ui_theme::active_theme().danger, 0.28)
}
#[inline]
fn my3_text() -> u32 {
    horizon_client::ui_theme::active_theme().text_primary
}
#[inline]
fn my3_muted() -> u32 {
    horizon_client::ui_theme::active_theme().text_muted
}

/// Smooth 60fps UI animation state across navigation, pages, accordions, theme previews, progress bars, and modals.
/// Automatically respects `motion::reduced_motion()` on low-end Android hardware.
pub(crate) struct AnimState {
    pub last_tick: std::time::Instant,
    pub last_page: Page,
    pub last_category: SettingsCategory,
    pub last_has_modal: bool,
    pub nav_pill_y: f32,
    pub nav_pill_vel: f32,
    pub target_nav_y: f32,
    pub page_fade: f32,
    pub page_slide: f32,
    pub sub_tab_t: f32,
    pub toast_anim: f32,
    pub progress_smooth: f32,
    pub modal_anim: f32,
    pub shimmer_phase: f32,
    pub section_expand: [f32; 3],
    pub theme_pulse: f32,
    pub intro_start: Option<std::time::Instant>,
    pub intro_elapsed: f32,
    pub intro_done: bool,
    pub switches: std::collections::HashMap<String, f32>,
    /// Seconds since the previous frame, for the small per-frame ramps.
    pub dt: f32,
    /// 0..1 press state of the control under the finger.
    pub press_anim: f32,
    /// 0..1 open state of each overlay, so they close as smoothly as they open.
    pub quick_t: f32,
    pub notes_t: f32,
    pub social_t: f32,
    pub logout_t: f32,
}

impl Default for AnimState {
    fn default() -> Self {
        Self {
            last_tick: std::time::Instant::now(),
            last_page: Page::Play,
            last_category: SettingsCategory::Overview,
            last_has_modal: false,
            nav_pill_y: 62.0,
            nav_pill_vel: 0.0,
            target_nav_y: 62.0,
            page_fade: 1.0,
            page_slide: 0.0,
            sub_tab_t: 1.0,
            toast_anim: 1.0,
            progress_smooth: 0.0,
            modal_anim: 0.0,
            shimmer_phase: 0.0,
            section_expand: [0.0; 3],
            theme_pulse: 1.0,
            intro_start: Some(std::time::Instant::now()),
            intro_elapsed: 0.0,
            intro_done: false,
            switches: std::collections::HashMap::new(),
            dt: 0.016,
            press_anim: 0.0,
            quick_t: 0.0,
            notes_t: 0.0,
            social_t: 0.0,
            logout_t: 0.0,
        }
    }
}

impl AnimState {
    pub fn step(
        &mut self,
        page: Page,
        category: SettingsCategory,
        target_nav_y: f32,
        has_modal: bool,
        sections: [bool; 3],
        pressed: bool,
    ) {
        let now = std::time::Instant::now();
        let intro_t0 = *self.intro_start.get_or_insert(now);
        self.intro_elapsed = now.duration_since(intro_t0).as_secs_f32();
        let raw_dt = now
            .duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.08);
        self.last_tick = now;
        self.target_nav_y = target_nav_y;

        self.dt = raw_dt;
        self.press_anim += ((if pressed { 1.0 } else { 0.0 }) - self.press_anim)
            * (raw_dt * 22.0).min(1.0);
        if horizon_client::ui_theme::motion::reduced_motion() {
            self.intro_done = true;
            self.last_page = page;
            self.last_category = category;
            self.last_has_modal = has_modal;
            self.nav_pill_y = target_nav_y;
            self.page_fade = 1.0;
            self.page_slide = 0.0;
            self.modal_anim = if has_modal { 1.0 } else { 0.0 };
            self.theme_pulse = 1.0;
            for i in 0..3 {
                self.section_expand[i] = if sections[i] { 1.0 } else { 0.0 };
            }
            return;
        }

        let page_changed =
            page != self.last_page || (page == Page::Settings && category != self.last_category);
        let modal_changed = has_modal != self.last_has_modal;
        self.last_has_modal = has_modal;

        if page_changed {
            self.last_page = page;
            self.last_category = category;
            self.page_fade = 0.0;
            self.page_slide = 18.0;
        }
        if modal_changed && has_modal {
            self.modal_anim = 0.0;
        }

        // Clamp first transition frame dt to 16ms so an idle gap before a tap never
        // consumes most of the entrance animation before the first frame renders.
        let dt = if page_changed || modal_changed {
            raw_dt.min(0.016)
        } else {
            raw_dt
        };

        let _speed = (dt * 14.0).min(1.0);
        horizon_client::ui_theme::motion::step_spring_damper(
            &mut self.nav_pill_y,
            &mut self.nav_pill_vel,
            target_nav_y,
            380.0,
            26.0,
            dt,
        );
        self.page_fade = (self.page_fade + dt * 5.0).min(1.0);
        self.page_slide *= (1.0 - (dt * 11.0).min(1.0)).max(0.0);
        self.sub_tab_t = (self.sub_tab_t + dt * 7.0).min(1.0);
        self.toast_anim = (self.toast_anim + dt * 6.5).min(1.0);
        let modal_target = if has_modal { 1.0 } else { 0.0 };
        self.modal_anim += (modal_target - self.modal_anim) * (dt * 14.0).min(1.0);
        self.theme_pulse = (self.theme_pulse + dt * 6.5).min(1.0);
        for i in 0..3 {
            let target = if sections[i] { 1.0 } else { 0.0 };
            self.section_expand[i] += (target - self.section_expand[i]) * (dt * 14.0).min(1.0);
        }
        self.shimmer_phase = (self.shimmer_phase + dt * 0.95) % 1.0;
    }

    pub fn trigger_page_transition(&mut self) {
        if !horizon_client::ui_theme::motion::reduced_motion() {
            self.last_tick = std::time::Instant::now();
            self.page_fade = 0.0;
            self.page_slide = 18.0;
        }
    }

    pub fn trigger_theme_pulse(&mut self) {
        if !horizon_client::ui_theme::motion::reduced_motion() {
            self.last_tick = std::time::Instant::now();
            self.theme_pulse = 0.0;
        }
    }

    pub fn step_switch(&mut self, key: &str, on: bool, dt: f32) -> f32 {
        if horizon_client::ui_theme::motion::reduced_motion() {
            return if on { 1.0 } else { 0.0 };
        }
        let target = if on { 1.0 } else { 0.0 };
        let entry = self.switches.entry(key.to_string()).or_insert(target);
        if (*entry - target).abs() > 0.001 {
            *entry += (target - *entry) * (dt * 16.0).min(1.0);
            if (*entry - target).abs() < 0.005 {
                *entry = target;
            }
        }
        *entry
    }

    pub fn is_active(&self) -> bool {
        if !self.intro_done {
            return true;
        }
        if horizon_client::ui_theme::motion::reduced_motion() {
            return false;
        }
        self.page_fade < 0.99
            || self.page_slide.abs() > 0.35
            || (self.nav_pill_y - self.target_nav_y).abs() > 0.25
            || self.nav_pill_vel.abs() > 0.5
            || self.sub_tab_t < 0.99
            || self.toast_anim < 0.99
            || (self.modal_anim > 0.01 && self.modal_anim < 0.99)
            || self.theme_pulse < 0.99
            || self.section_expand.iter().any(|v| *v > 0.01 && *v < 0.99)
            || self.switches.values().any(|v| *v > 0.005 && *v < 0.995)
            || (self.press_anim > 0.005 && self.press_anim < 0.995)
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Page(Page),
    SettingsCat(SettingsCategory),
    Play,
    PauseInstall,
    CancelInstall,
    PauseCatalogDownload,
    CancelCatalogDownload,
    Search,
    /// Join the Indian server list's row `usize` on the next launch.
    ServerConnect(usize),
    /// Join whatever address was typed into the Play screen's search box.
    JoinTypedAddress,
    /// Ping the server list again now.
    ServerRefresh,
    ShaderSource(crate::shader_catalog::Origin),
    ModSource(crate::shader_catalog::Origin),
    SetCompilerMode(crate::catalog::CompilerMode),
    CompilerRunQuery,
    CompilerPortLocal(usize),
    Field(&'static str),
    FinishNameEdit,
    Install(usize),
    OpenProject(usize),
    OpenBundledProject(&'static str),
    CloseProjectModal,
    SelectModalVersion(usize),
    InstallModalProject,
    Import(horizon_client::content_files::Kind),
    OpenFolder(horizon_client::content_files::Kind),
    ToggleSection(usize),
    ToggleLocal(usize),
    DeleteLocal(usize),
    ConfirmDeleteLocal,
    ConfirmExit,
    /// Ask before leaving, from the top bar's close button.
    RequestExit,
    /// Open or close the notifications panel under the top bar's bell.
    ToggleNotifications,
    /// Open or close the row of social links under the top bar's icons.
    ToggleSocialMenu,
    CloseSocialMenu,
    /// Open one of the social links in the browser.
    SocialLink(u8),
    CloseNotifications,
    /// The notifications panel's own close button: a control, so it highlights.
    CloseNotificationsButton,
    ClearNotifications,
    ViewAllNotifications,
    Next,
    Previous,
    Profile,
    Logs,
    RecordPerformance,
    ExportPerformance,
    ExportDiagnostics,
    Account,
    AddAccount,
    SignIn,
    ElySignIn,
    MicrosoftAccount,
    OfflineAccount,
    SubmitEly,
    SavedAccounts,
    SavedPage(bool),
    SelectAccount(usize),
    SelectOffline,
    WardrobeKind(bool),
    WardrobeSelect(usize),
    WardrobeImport,
    WardrobeCloud,
    WardrobeUpload,
    WardrobeActivateCape(usize),
    WardrobeUseCloud,
    WardrobeModel,
    WardrobeRotate(i8),
    WardrobeZoom(bool),
    WardrobeHideCape,
    DeviceSignIn,
    CopyLoginCode,
    CancelLogin,
    ReviewApp,
    Repository,
    Discord,
    SignOut,
    LoginLink,
    CloseLogin,
    Renderer,
    RenderScale,
    ChooseRenderScale(crate::display::RenderScale),
    UiScale,
    ChooseUiScale(u32),
    GuiScale,
    Orientation,
    InputHost,
    ChooseInputHost(crate::catalog::InputHost),
    ChooseOrientation(crate::catalog::Orientation),
    ChooseRenderer(crate::catalog::RendererMode),
    ChooseProfile(u32),
    Dismiss,
    Immersive,
    Cutout,
    Aspect,
    ChooseAspect(crate::display::Aspect),
    DisplayHz,
    ChooseDisplayHz(u16),
    CacheBudget,
    ChooseCacheBudget(u32),
    ToggleBundled(&'static str),
    WorldFiles,
    GameFiles,
    WorkerLimit,
    ChooseWorkerLimit(u32),
    PerformanceHints,
    GpuProfile,
    // Video settings actions (options.txt)
    RenderScaleDelta(i32),
    RenderDistDelta(i32),
    SimDistDelta(i32),
    CycleMaxFps,
    CycleGraphicsPreset,
    ToggleVsync,
    ToggleSmoothLighting,
    CycleClouds,
    ToggleMenuBlur,
    FovDelta(f32),
    // Animation & Diagnostics Modal actions
    ToggleLauncherAnimations,
    ToggleGameAnimations,
    CloseDiagnosticsSummary,
    OpenReportsFolder,
    // Experimental settings actions
    ToggleSuperPerf,
    ToggleBatteryPerf,
    ToggleMaxFpsMode,
    ToggleZeroLatencyTouch,
    ToggleFastChunkUpload,
    // Controls & Control Editor actions
    OpenControlEditor,
    CloseControlEditor,
    ControlProfileChooser,
    ChooseControlProfile(u32),
    SaveControlProfileAsNew,
    ExportControlProfile,
    ImportControlProfile,
    MouseSensDelta(f32),
    TouchSensDelta(f32),
    VirtualMouseSpeedDelta(f32),
    ButtonScaleDelta(f32),
    ToggleControlScheme,
    SelectControlMode(horizon_client::touch::ControlStyle),
    CopyActivePreset,
    EditActivePresetMeta,
    ConfirmReplaceDuplicatePreset,
    CancelReplaceDuplicatePreset,
    ToggleSplitControls,
    ToggleSprintLatch,
    ToggleLeftHanded,
    ToggleInvertY,
    ToggleGyro,
    GyroSensDelta(f32),
    ToggleVirtualMouseEnabled,
    PointerSizeDelta(f32),
    CycleJoystickZone,
    ToggleTouchVibrate,
    ToggleAutoJump,
    ToggleInventoryControls,
    // Theme customization actions (Settings -> Launcher Settings -> Theme)
    SelectThemePreset(horizon_client::ui_theme::ThemePreset),
    SetThemeAppearance(horizon_client::ui_theme::ThemeAppearance),
    SetThemeBackgroundMode(horizon_client::ui_theme::BackgroundMode),
    SetGradientDirection(horizon_client::ui_theme::GradientDirection),
    ToggleGradientThreeStops,
    StepGradientMidPos(i8),
    SelectAccentSwatch(u32),
    SelectBgSwatch(u32),
    SelectGradStartSwatch(u32),
    SelectGradEndSwatch(u32),
    ResetTheme,
    // The start screen's quick menu, the account card and the section screens.
    AccountQuickMenu,
    CloseQuickMenu,
    QuickProfile,
    QuickCosmetics,
    QuickRedeem,
    QuickSettings,
    QuickHelp,
    AskLogOut,
    CancelLogOut,
    ConfirmLogOut,
    ToggleDarkBackground,
    ToggleCharacterOnTop,
    FriendsTab(u8),
    FriendAction(usize),
    AddFriend,
    OpenNews,
    CloseNews,
    NewsUpdate,
    ChangeCape,
    ChangePassword,
    ManageSubscription,
    DeleteAccount,
    // Intro & Installed / File Manager actions
    SkipIntro,
    SetInstalledSubTab(crate::catalog::InstalledSubTab),
    SetInstalledFilter(crate::catalog::InstalledFilter),
    CycleInstalledSort,
    ExportLocal(usize),
    FmNavigateRoot(&'static str),
    FmBreadcrumb(usize),
    FmBack,
    FmForward,
    FmUp,
    FmOpenEntry(usize),
    FmToggleSelect(usize),
    FmSelectAll,
    FmClearSelection,
    FmCopy,
    FmCut,
    FmPaste,
    FmImportHere,
    FmImportFolderHere,
    FmOpenNewFolder,
    FmSubmitNewFolder,
    FmOpenRename(usize),
    FmOpenRenameSelected,
    FmSubmitRename,
    FmRequestDeleteSingle(usize),
    FmRequestDeleteSelected,
    FmConfirmDelete,
    FmOpenDetails(usize),
    FmExportSingle(usize),
    FmExportSelected,
    FmCloseModal,
    OpenUpdateScreen,
    CloseUpdateScreen,
    TriggerUpdateInstall,
    CheckForUpdates,
}

pub(super) fn button(
    ui: &mut Ui,
    targets: &mut Vec<([f32; 4], Action)>,
    rect: [f32; 4],
    label: &str,
    action: Action,
    accent: bool,
) {
    let [x, y, w, h] = rect;
    let radius = (h * 0.22).clamp(6.0, 10.0);
    ui.rounded(
        x,
        y,
        w,
        h,
        radius,
        if accent {
            my3_accent()
        } else {
            my3_surface_high()
        },
    );
    if !accent {
        ui.stroke_rounded(x, y, w, h, radius, 2.0, my3_border());
    } else {
        ui.stroke_rounded(
            x,
            y,
            w,
            h,
            radius,
            2.0,
            color::with_alpha(my3_text(), 0.24),
        );
    }
    let padding = (w * 0.055).clamp(4.0, 9.0);
    let avail_w = (w - 2.0 * padding).max(16.0);
    let mut font = if w < 90.0 {
        12.5
    } else if h <= 36.0 {
        13.5
    } else {
        14.5
    };
    while font > 9.5 && ui.measure(Face::Medium, font, label) > avail_w {
        font -= 0.5;
    }
    let fitted = ui.fit_text(Face::Medium, font, label, avail_w);
    let text_w = ui.measure(Face::Medium, font, &fitted);
    let left_align = matches!(action, Action::Field(_)) || label.ends_with(" v");
    let tx = if left_align {
        x + padding
    } else {
        x + ((w - text_w) * 0.5).max(padding)
    };
    let ty = y + ((h - font * 1.45) * 0.5).max(2.0);
    ui.text(
        Face::Medium,
        font,
        tx,
        ty,
        if accent { my3_on_accent() } else { my3_text() },
        &fitted,
    );
    if let Some(c) = ui.clip_rect(rect) {
        targets.push((c, action));
    }
}

fn toggle(
    ui: &mut Ui,
    targets: &mut Vec<([f32; 4], Action)>,
    rect: [f32; 4],
    on: bool,
    action: Action,
    switch_t: f32,
) {
    let [x, y, w, h] = rect;
    ui.text(
        Face::Medium,
        13.5,
        x,
        y + (h - 20.0) * 0.5,
        if on { my3_accent() } else { my3_muted() },
        if on { "Enabled" } else { "Off" },
    );
    let track_x = x + w - 52.0;
    let track_y = y + (h - 28.0) * 0.5;
    ui.m3_switch_animated(track_x, track_y, switch_t);
    if let Some(c) = ui.clip_rect([x, y, w, h]) {
        targets.push((c, action));
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_setting_card(
    ui: &mut Ui,
    targets: &mut Vec<([f32; 4], Action)>,
    list_targets: &mut Vec<([f32; 4], Action)>,
    anim: &mut AnimState,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    subtitle: &str,
    right_control: SettingControl<'_>,
) {
    if let SettingControl::SectionHeader(badge, icon) = right_control {
        ui.rounded(x, y + 5.0, w, h - 8.0, 8.0, my3_surface());
        ui.stroke_rounded(x, y + 5.0, w, h - 8.0, 8.0, 2.0, my3_border());
        ui.rounded(x + 12.0, y + (h - 34.0) * 0.5 + 1.0, 34.0, 34.0, 6.0, my3_accent_soft());
        ui.icon(icon, x + 20.0, y + (h - 18.0) * 0.5 + 1.0, 18.0, my3_accent());
        let text_max = (w - 174.0).max(90.0);
        let fitted_title = ui.fit_text(Face::SemiBold, 14.0, title, text_max);
        ui.text(
            Face::SemiBold,
            14.0,
            x + 56.0,
            y + 12.0,
            my3_accent(),
            &fitted_title,
        );
        let fitted_sub = ui.fit_text(Face::Regular, 12.0, subtitle, text_max);
        ui.text(
            Face::Regular,
            12.0,
            x + 56.0,
            y + 33.0,
            my3_muted(),
            &fitted_sub,
        );
        let chip_w = (ui.measure(Face::SemiBold, 11.2, badge) + 22.0).clamp(68.0, 134.0);
        let chip_x = x + w - chip_w - 14.0;
        let chip_y = y + (h - 26.0) * 0.5 + 1.0;
        ui.rounded(chip_x, chip_y, chip_w, 26.0, 6.0, my3_accent_soft());
        ui.stroke_rounded(chip_x, chip_y, chip_w, 26.0, 6.0, 2.0, my3_accent());
        ui.centered_fit(
            Face::SemiBold,
            11.0,
            [chip_x + 4.0, chip_y, chip_w - 8.0, 26.0],
            my3_accent(),
            badge,
        );
        return;
    }

    let is_active_card = matches!(
        right_control,
        SettingControl::Toggle(true, _)
            | SettingControl::Button(_, _, true)
            | SettingControl::TextField { active: true, .. }
    );
    ui.rounded(
        x,
        y + 1.0,
        w,
        (h - 2.0).max(24.0),
        8.0,
        if is_active_card {
            my3_surface_high()
        } else {
            my3_card_bg()
        },
    );
    ui.stroke_rounded(
        x,
        y + 1.0,
        w,
        (h - 2.0).max(24.0),
        8.0,
        2.0,
        if is_active_card {
            my3_accent()
        } else {
            my3_card_border()
        },
    );
    if is_active_card {
        ui.rounded(
            x + 4.0,
            y + 12.0,
            3.5,
            (h - 24.0).max(12.0),
            1.8,
            my3_accent(),
        );
    }

    let text_max = (w - 236.0).max(90.0);
    let fitted_title = ui.fit_text(Face::SemiBold, 15.0, title, text_max);
    ui.text(
        Face::SemiBold,
        15.0,
        x + 16.0,
        y + 10.0,
        my3_text(),
        &fitted_title,
    );
    let fitted_sub = ui.fit_text(Face::Regular, 13.0, subtitle, text_max);
    ui.text(
        Face::Regular,
        13.0,
        x + 16.0,
        y + 34.0,
        my3_muted(),
        &fitted_sub,
    );

    match right_control {
        SettingControl::SectionHeader(..) => {}
        SettingControl::Toggle(on, action) => {
            let rect = [x + w - 126.0, y + (h - 42.0) * 0.5, 112.0, 42.0];
            list_targets.push((rect, action));
            let switch_t = anim.step_switch(title, on, 0.016);
            toggle(ui, targets, rect, on, action, switch_t);
        }
        SettingControl::Button(label, action, accent) => {
            let bw = 182.0f32.min(w * 0.44);
            let rect = [x + w - bw - 14.0, y + (h - 42.0) * 0.5, bw, 42.0];
            list_targets.push((rect, action));
            button(ui, targets, rect, label, action, accent);
        }
        SettingControl::TextField {
            label,
            value,
            hint,
            active,
            action,
        } => {
            let bw = 186.0f32.min(w * 0.46);
            let fh = if label.is_empty() { 36.0 } else { 42.0 };
            let rect = ui.text_field(
                x + w - bw - 14.0,
                y + (h - fh) * 0.5,
                bw,
                fh,
                label,
                value,
                hint,
                active,
            );
            list_targets.push((rect, action));
            if let Some(c) = ui.clip_rect(rect) {
                targets.push((c, action));
            }
        }
        SettingControl::Stepper(value_label, minus_action, plus_action) => {
            let right_x = x + w - 14.0;
            let plus_rect = [right_x - 42.0, y + (h - 42.0) * 0.5, 42.0, 42.0];
            let val_w = 92.0;
            let val_x = plus_rect[0] - val_w - 6.0;
            let minus_rect = [val_x - 42.0 - 6.0, y + (h - 42.0) * 0.5, 42.0, 42.0];

            ui.rounded(
                val_x,
                y + (h - 42.0) * 0.5,
                val_w,
                42.0,
                8.0,
                my3_surface(),
            );
            ui.stroke_rounded(val_x, y + (h - 42.0) * 0.5, val_w, 42.0, 8.0, 2.0, my3_border());
            let fitted_v = ui.fit_text(Face::SemiBold, 13.5, value_label, val_w - 10.0);
            let tw = ui.measure(Face::SemiBold, 13.5, &fitted_v);
            ui.text(
                Face::SemiBold,
                13.5,
                val_x + (val_w - tw) * 0.5,
                y + (h - 20.0) * 0.5,
                my3_accent(),
                &fitted_v,
            );
            list_targets.push((minus_rect, minus_action));
            list_targets.push((plus_rect, plus_action));
            button(ui, targets, minus_rect, "-", minus_action, false);
            button(ui, targets, plus_rect, "+", plus_action, true);
        }
        SettingControl::Slider {
            value_label,
            fraction,
            minus_action,
            plus_action,
        } => {
            let right_x = x + w - 14.0;
            let plus_rect = [right_x - 40.0, y + (h - 40.0) * 0.5, 40.0, 40.0];
            let track_w = 116.0f32.min((w * 0.26).max(78.0));
            let track_x = plus_rect[0] - track_w - 6.0;
            let minus_rect = [track_x - 40.0 - 6.0, y + (h - 40.0) * 0.5, 40.0, 40.0];

            let pill_y = y + (h - 40.0) * 0.5;
            ui.rounded(track_x, pill_y, track_w, 40.0, 8.0, my3_surface());
            ui.stroke_rounded(track_x, pill_y, track_w, 40.0, 8.0, 2.0, my3_border());

            // M3 Expressive Value Label + Linear Track Bar with Active Thumb
            let fitted_v = ui.fit_text(Face::SemiBold, 12.0, value_label, track_w - 12.0);
            let tw = ui.measure(Face::SemiBold, 12.0, &fitted_v);
            ui.text(
                Face::SemiBold,
                12.0,
                track_x + (track_w - tw) * 0.5,
                pill_y + 4.0,
                my3_accent(),
                &fitted_v,
            );

            let bar_x = track_x + 10.0;
            let bar_w = (track_w - 20.0).max(24.0);
            let bar_y = pill_y + 23.0;
            let t = fraction.clamp(0.0, 1.0);
            let is_dragging = ACTIVE_SLIDER_DRAG.with(|c| {
                c.get().is_some_and(|(_, bx, _)| (bx - bar_x).abs() < 1.0)
            });
            ui.m3_expressive_slider(bar_x, bar_y, bar_w, 6.0, t, is_dragging);

            let left_half = [track_x, pill_y, track_w * 0.5, 36.0];
            let right_half = [track_x + track_w * 0.5, pill_y, track_w * 0.5, 36.0];
            if let Some(c) = ui.clip_rect([track_x, pill_y, track_w, 36.0]) {
                SLIDER_TRACK_TARGETS.with(|t| t.borrow_mut().push((c, minus_action, bar_x, bar_w)));
            }
            if let Some(c) = ui.clip_rect(left_half) {
                targets.push((c, minus_action));
            }
            if let Some(c) = ui.clip_rect(right_half) {
                targets.push((c, plus_action));
            }
            list_targets.push((left_half, minus_action));
            list_targets.push((right_half, plus_action));
            list_targets.push((minus_rect, minus_action));
            list_targets.push((plus_rect, plus_action));
            button(ui, targets, minus_rect, "-", minus_action, false);
            button(ui, targets, plus_rect, "+", plus_action, true);
        }
    }
}

enum SettingControl<'a> {
    SectionHeader(&'a str, Icon),
    Toggle(bool, Action),
    Button(&'a str, Action, bool),
    TextField {
        label: &'a str,
        value: &'a str,
        hint: &'a str,
        active: bool,
        action: Action,
    },
    #[allow(dead_code)]
    Stepper(&'a str, Action, Action),
    Slider {
        value_label: &'a str,
        fraction: f32,
        minus_action: Action,
        plus_action: Action,
    },
}

/// A sun: a disc with eight short rays. The rail's foot tile uses it for the
/// appearance screen, the way the mockup draws it.
fn draw_sun_glyph(ui: &mut Ui, cx: f32, cy: f32, r: f32, color: u32) {
    ui.rounded(cx - r * 0.55, cy - r * 0.55, r * 1.1, r * 1.1, r * 0.55, color);
    for i in 0..8 {
        let a = std::f32::consts::TAU * (i as f32) / 8.0;
        let (sa, ca) = a.sin_cos();
        let (dx, dy) = (ca * r * 0.95, sa * r * 0.95);
        let w = r * 0.22;
        ui.fill(cx + dx - w * 0.5, cy + dy - w * 0.5, w, w, color);
    }
}

/// The mockup's own colours: the purple primary, a neutral dark secondary, and
/// near-black panels. They stay put whatever theme is picked.
fn nex_primary() -> u32 {
    color::hex(0x7C3AED, 255)
}

fn nex_secondary() -> u32 {
    color::hex(0x1B1D23, 255)
}

fn nex_card() -> u32 {
    color::with_alpha(color::hex(0x0B0D12, 255), 0.86)
}

fn nex_border() -> u32 {
    color::with_alpha(color::hex(0xFFFFFF, 255), 0.10)
}

/// The links the top bar's social row offers: his own YouTube and Instagram,
/// the project's issue tracker for support, and the plain front page for the
/// two accounts that have no handle yet.
const SOCIAL_LINKS: [(&str, &str); 5] = [
    ("X", "https://x.com/"),
    ("YouTube", "https://www.youtube.com/@NOX_YT99"),
    ("Instagram", "https://www.instagram.com/nox_yt69"),
    ("Support", "https://github.com/GoyDevv/Horizon-Android/issues"),
    ("Telegram", "https://telegram.org/"),
];

/// A bell: a dome, a lip and a clapper, drawn with the launcher's primitives.
fn draw_bell_glyph(ui: &mut Ui, cx: f32, cy: f32, size: f32, color: u32) {
    let w = size;
    let h = size;
    let top = cy - h * 0.5;
    // dome
    ui.rounded(cx - w * 0.34, top + h * 0.10, w * 0.68, h * 0.52, w * 0.34, color);
    // body
    ui.fill(cx - w * 0.34, top + h * 0.36, w * 0.68, h * 0.30, color);
    // lip
    ui.rounded(cx - w * 0.46, top + h * 0.62, w * 0.92, h * 0.14, h * 0.07, color);
    // clapper
    ui.rounded(cx - w * 0.11, top + h * 0.80, w * 0.22, h * 0.18, w * 0.11, color);
}

fn page_icon(page: Page) -> Icon {
    match page {
        Page::Play => Icon::Play,
        Page::Mods => Icon::Mods,
        Page::Packs => Icon::Packs,
        Page::Shaders => Icon::Shaders,
        Page::Compiler => Icon::Terminal,
        Page::Installed => Icon::Installed,
        Page::Settings => Icon::Settings,
        Page::Skins => Icon::Skins,
        Page::Account => Icon::Skins,
        Page::Friends => Icon::Gamepad,
        Page::News => Icon::FileText,
        Page::NexSettings => Icon::Settings,
    }
}

fn icon_action_button(
    ui: &mut Ui,
    targets: &mut Vec<([f32; 4], Action)>,
    rect: [f32; 4],
    bg: u32,
    icon: Icon,
    action: Action,
) {
    let [x, y, w, h] = rect;
    ui.rounded(x, y, w, h, 8.0, bg);
    ui.stroke_rounded(x, y, w, h, 8.0, 2.0, my3_border());
    let icon_size = 18.0;
    ui.icon(
        icon,
        x + (w - icon_size) * 0.5,
        y + (h - icon_size) * 0.5,
        icon_size,
        my3_text(),
    );
    targets.push((rect, action));
}

#[allow(clippy::too_many_arguments)]
fn draw_my3_progress_view(
    ui: &mut Ui,
    targets: &mut Vec<([f32; 4], Action)>,
    content_x: f32,
    content_w: f32,
    h: f32,
    title: &str,
    subtitle_left: &str,
    subtitle_right: &str,
    speed_label: &str,
    eta_label: &str,
    step_index: usize,
    steps: &[&str],
    fraction: f32,
    shimmer_phase: f32,
    stage_text: &str,
    paused: bool,
    pause_action: Action,
    cancel_action: Action,
) {
    let clamped = fraction.clamp(0.0, 1.0);
    let pulse = (shimmer_phase * std::f32::consts::TAU).sin() * 0.5 + 0.5;

    // Material 3 Expressive Elevated Surface Container
    let card_y = (h * 0.14).clamp(58.0, 88.0);
    let card_h = (h - card_y - 20.0).clamp(218.0, 326.0);
    ui.rounded(content_x, card_y, content_w, card_h, 10.0, nex_secondary());
    ui.stroke_rounded(content_x, card_y, content_w, card_h, 10.0, 2.0, my3_border());

    let inner_x = content_x + 18.0;
    let inner_w = (content_w - 36.0).max(120.0);
    let head_y = card_y + 16.0;

    // 1. Animated Header Icon Badge + Title & Live Percentage Pill
    let badge_sz = 44.0;
    if !paused {
        let halo_pad = 2.0 + pulse * 2.5;
        ui.rounded(
            inner_x - halo_pad,
            head_y - halo_pad,
            badge_sz + halo_pad * 2.0,
            badge_sz + halo_pad * 2.0,
            10.0,
            color::with_alpha(nex_primary(), 0.12 + 0.10 * pulse),
        );
    }
    ui.rounded(inner_x, head_y, badge_sz, badge_sz, 8.0, my3_accent_soft());
    ui.stroke_rounded(inner_x, head_y, badge_sz, badge_sz, 8.0, 2.0, nex_primary());
    let header_icon = if paused {
        Icon::Pause
    } else if clamped >= 0.99 {
        Icon::Check
    } else {
        Icon::Packs
    };
    ui.icon(
        header_icon,
        inner_x + 11.0,
        head_y + 11.0,
        22.0,
        nex_primary(),
    );

    let pct_str = format!("{:.0}%", clamped * 100.0);
    let pct_pill_w = (ui.measure(Face::SemiBold, 13.0, &pct_str) + 20.0).max(54.0);
    let pct_pill_x = inner_x + inner_w - pct_pill_w;
    ui.rounded(pct_pill_x, head_y, pct_pill_w, 26.0, 7.0, nex_primary());
    ui.centered_fit(
        Face::SemiBold,
        12.5,
        [pct_pill_x + 4.0, head_y, pct_pill_w - 8.0, 26.0],
        my3_on_accent(),
        &pct_str,
    );

    let right_w = ui.measure(Face::Medium, 12.0, subtitle_right);
    ui.text(
        Face::Medium,
        12.0,
        inner_x + inner_w - right_w,
        head_y + 30.0,
        my3_muted(),
        subtitle_right,
    );

    let title_x = inner_x + badge_sz + 14.0;
    let title_max = (pct_pill_x - title_x - 12.0).max(80.0);
    let title_fitted = ui.fit_text(Face::SemiBold, 19.0, title, title_max);
    ui.text(
        Face::SemiBold,
        19.0,
        title_x,
        head_y - 1.0,
        my3_text(),
        &title_fitted,
    );

    let step_badge = format!(
        "Step {} of {}",
        (step_index + 1).min(steps.len().max(1)),
        steps.len().max(1)
    );
    let step_badge_w = (ui.measure(Face::SemiBold, 11.2, &step_badge) + 16.0).max(74.0);
    ui.rounded(
        title_x,
        head_y + 25.0,
        step_badge_w,
        22.0,
        6.0,
        nex_secondary(),
    );
    ui.stroke_rounded(
        title_x,
        head_y + 25.0,
        step_badge_w,
        22.0,
        6.0,
        2.0,
        nex_primary(),
    );
    ui.centered_fit(
        Face::SemiBold,
        11.2,
        [title_x + 4.0, head_y + 25.0, step_badge_w - 8.0, 22.0],
        nex_primary(),
        &step_badge,
    );

    let left_x = title_x + step_badge_w + 10.0;
    let left_max = (inner_x + inner_w - right_w - left_x - 12.0).max(50.0);
    let left_fitted = ui.fit_text(Face::Regular, 12.0, subtitle_left, left_max);
    ui.text(
        Face::Regular,
        12.0,
        left_x,
        head_y + 27.0,
        my3_muted(),
        &left_fitted,
    );

    // 2. Material 2026 (M3 Expressive) Wavy Linear Progress Indicator & Morphing Spinner
    let bar_y = head_y + 56.0;
    let bar_h = 14.0;
    ui.m3_wavy_progress(inner_x, bar_y, inner_w, bar_h, clamped, shimmer_phase, paused);
    if !paused {
        ui.m3_wavy_circular_spinner(pct_pill_x - 16.0, head_y + 13.0, 8.5, shimmer_phase);
    }

    // 3. Telemetry Sub-Card (Active Stage + Transfer Speed & ETA)
    let telem_y = bar_y + 22.0;
    let telem_h = 34.0;
    ui.rounded(inner_x, telem_y, inner_w, telem_h, 8.0, nex_card());
    ui.stroke_rounded(inner_x, telem_y, inner_w, telem_h, 8.0, 2.0, nex_border());
    ui.icon(
        if paused { Icon::Pause } else { Icon::Terminal },
        inner_x + 10.0,
        telem_y + 8.0,
        14.0,
        nex_primary(),
    );
    let metrics_line = format!("{speed_label}  •  {eta_label}");
    let metrics_w = ui.measure(Face::Medium, 12.0, &metrics_line);
    let stage_line = if paused {
        format!("Paused • {stage_text}")
    } else {
        stage_text.to_owned()
    };
    let stage_max = (inner_w - metrics_w - 44.0).max(70.0);
    let stage_fitted = ui.fit_text(Face::Regular, 12.0, &stage_line, stage_max);
    ui.text(
        Face::Regular,
        12.0,
        inner_x + 30.0,
        telem_y + 6.0,
        my3_text(),
        &stage_fitted,
    );
    ui.text(
        Face::Medium,
        12.0,
        inner_x + inner_w - metrics_w - 10.0,
        telem_y + 6.0,
        nex_primary(),
        &metrics_line,
    );

    // 4. Multi-Step Pipeline Cards with Dedicated Vector Icons
    let step_y = telem_y + 40.0;
    if !steps.is_empty() {
        let gap = 8.0;
        let n = steps.len() as f32;
        let pill_w = ((inner_w - gap * (n - 1.0)) / n).max(40.0);
        let pill_h = 32.0;
        for (idx, name) in steps.iter().enumerate() {
            let px = inner_x + idx as f32 * (pill_w + gap);
            let done = idx < step_index;
            let active = idx == step_index;
            let bg = if active {
                my3_accent_soft()
            } else if done {
                nex_secondary()
            } else {
                nex_card()
            };
            let border_col = if active || done {
                nex_primary()
            } else {
                nex_border()
            };
            ui.rounded(px, step_y, pill_w, pill_h, 8.0, bg);
            ui.stroke_rounded(px, step_y, pill_w, pill_h, 8.0, 2.0, border_col);

            let step_icon = if done {
                Icon::Check
            } else {
                match *name {
                    "Manifest" | "Resolve" => Icon::FileText,
                    "Metadata" => Icon::Terminal,
                    "Client JAR" | "Download" => Icon::Packs,
                    "Verify" => Icon::Search,
                    "Extract" => Icon::Folder,
                    _ => Icon::Play,
                }
            };
            let fg = if active || done {
                my3_text()
            } else {
                my3_muted()
            };
            let ic_col = if active || done {
                nex_primary()
            } else {
                my3_muted()
            };
            ui.icon(step_icon, px + 7.0, step_y + 9.0, 14.0, ic_col);
            let fitted = ui.fit_text(Face::Medium, 11.0, name, (pill_w - 26.0).max(16.0));
            ui.text(Face::Medium, 11.0, px + 24.0, step_y + 8.0, fg, &fitted);

            if active && !paused {
                let sub_w = ((pill_w - 12.0) * (0.25 + 0.75 * pulse)).max(8.0);
                ui.rounded(
                    px + 6.0,
                    step_y + pill_h - 3.5,
                    sub_w,
                    2.0,
                    1.0,
                    nex_primary(),
                );
            }
        }
    }

    // 5. Bottom-Right Obsidian Action Buttons (>=44dp Pause/Resume & Cancel)
    let btn_y = (card_y + card_h - 54.0).max(step_y + 40.0);
    let btn_h = 44.0;
    let cancel_w = 106.0;
    let pause_w = 114.0;
    let cancel_x = inner_x + inner_w - cancel_w;
    let pause_x = cancel_x - pause_w - 10.0;

    let pause_rect = [pause_x, btn_y, pause_w, btn_h];
    ui.rounded(pause_rect[0], pause_rect[1], pause_rect[2], pause_rect[3], 8.0, my3_pause_bg());
    ui.stroke_rounded(pause_rect[0], pause_rect[1], pause_rect[2], pause_rect[3], 8.0, 2.0, nex_primary());
    ui.icon(
        if paused { Icon::Play } else { Icon::Pause },
        pause_rect[0] + 14.0,
        pause_rect[1] + 14.0,
        16.0,
        nex_primary(),
    );
    ui.text(
        Face::SemiBold,
        13.0,
        pause_rect[0] + 36.0,
        pause_rect[1] + 13.0,
        my3_text(),
        if paused { "Resume" } else { "Pause" },
    );
    targets.push((pause_rect, pause_action));

    let cancel_rect = [cancel_x, btn_y, cancel_w, btn_h];
    ui.rounded(cancel_rect[0], cancel_rect[1], cancel_rect[2], cancel_rect[3], 8.0, my3_cancel_bg());
    ui.stroke_rounded(
        cancel_rect[0],
        cancel_rect[1],
        cancel_rect[2],
        cancel_rect[3],
        8.0,
        2.0,
        horizon_client::ui_theme::active_theme().danger,
    );
    ui.icon(
        Icon::Close,
        cancel_rect[0] + 12.0,
        cancel_rect[1] + 10.0,
        16.0,
        my3_text(),
    );
    ui.text(
        Face::SemiBold,
        12.5,
        cancel_rect[0] + 34.0,
        cancel_rect[1] + 9.0,
        my3_text(),
        "Cancel",
    );
    targets.push((cancel_rect, cancel_action));
}

impl Launcher {
    /// The same spatial focus algorithm as the game's controller menus.
    pub(super) fn navigate(&mut self, key: &KeyEvent) -> bool {
        self.navigate_key(&key.logical_key)
    }
    pub(super) fn navigate_key(&mut self, key: &winit::keyboard::Key) -> bool {
        use horizon_client::gamepad::{self, Button};
        use winit::keyboard::{Key, NamedKey};
        if self.pending_focus.is_some() {
            return true;
        }
        if self.catalog.editing.is_some() || self.targets.is_empty() {
            return false;
        }
        let button = match key {
            Key::Named(NamedKey::ArrowUp) => Button::DPadUp,
            Key::Named(NamedKey::ArrowDown) => Button::DPadDown,
            Key::Named(NamedKey::ArrowLeft) => Button::DPadLeft,
            Key::Named(NamedKey::ArrowRight) => Button::DPadRight,
            Key::Named(NamedKey::Tab) => {
                self.key_nav = true;
                self.focus = Some(self.focus.map_or(0, |i| (i + 1) % self.targets.len()));
                return true;
            }
            _ => return false,
        };
        // A key or a d-pad reached the grid: the focus ring belongs on screen from
        // here on, including while focus moves through a list.
        self.key_nav = true;
        if matches!(button, Button::DPadUp | Button::DPadDown)
            && let Some((_, action)) = self.focus.and_then(|i| self.targets.get(i))
            && let Some(index) = self.list_targets.iter().position(|(_, a)| a == action)
        {
            let rects: Vec<_> = self.list_targets.iter().map(|(r, _)| *r).collect();
            if let Some(next) = gamepad::focus_step_strict(rects[index], button, &rects)
                && let Some(view) = self.list_view
            {
                let (rect, action) = self.list_targets[next];
                let scroll = if let Some(chooser) = &mut self.chooser {
                    &mut chooser.scroll
                } else if let Some(modal) = &mut self.catalog.project_modal {
                    &mut modal.scroll
                } else {
                    &mut self.catalog.scroll
                };
                *scroll = super::gesture::reveal(*scroll, rect, view);
                self.pending_focus = Some(action);
                self.focus = None;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                return true;
            }
        }
        self.key_nav = true;
        self.focus = Some(
            if let Some(index) = self.focus.filter(|i| *i < self.targets.len()) {
                let rects: Vec<_> = self.targets.iter().map(|(rect, _)| *rect).collect();
                gamepad::focus_step_rect(rects[index], button, &rects).unwrap_or(index)
            } else {
                0
            },
        );
        true
    }

    pub(super) fn draw_pages(&mut self) -> Result<()> {
        // Page drawing borrows `self` mutably (settings and the project modal do), so lend the
        // renderer and its resources out as plain locals while the frame is built, and put them
        // back whatever the result is.
        let Some(mut r) = self.renderer.take() else {
            return Ok(());
        };
        let Some(gui) = self.gui.take() else {
            self.renderer = Some(r);
            return Ok(());
        };
        let result = self.draw_pages_with(&mut r, &gui);
        if result.is_ok() {
            crate::android::first_frame_shown();
        }
        self.renderer = Some(r);
        self.gui = Some(gui);
        result
    }

    /// Draws one launcher frame with the renderer lent out (see `draw_pages`).
    fn draw_pages_with(&mut self, r: &mut Renderer, gui: &game::UiResources) -> Result<()> {
        if r.suspended {
            return Ok(());
        }
        custom_background_poll(&self.home);
        self.targets.clear();
        SLIDER_TRACK_TARGETS.with(|t| t.borrow_mut().clear());
        self.list_targets.clear();
        self.list_view = None;
        self.list_view_x = None;

        // Fullscreen MCPE + GoyControl Editor with Draggable Floating Menu Pod
        if let Some(tc) = &mut self.control_editor {
            let game_home = self.catalog.config.game_home(&self.home);
            let prev_cwd = std::env::current_dir().ok();
            let _ = std::env::set_current_dir(&game_home);
            let mut b = HudBatch::new([r.config.width, r.config.height]);
            tc.viewport(r.config.width, r.config.height);
            let profile_name = tc.settings.active_profile.clone();
            horizon_client::touch_ui::draw_hud_editor(tc, &mut b, &gui.atlas, &profile_name, None);
            if let Some(prev) = prev_cwd {
                let _ = std::env::set_current_dir(prev);
            }
            if !r.render(&game::loading_frame(&b))? && !b.patches.is_empty() {
                horizon_client::ui_theme::reset_atlas();
            }
            return Ok(());
        }

        let mut b = HudBatch::new([r.config.width, r.config.height]);
        // The launcher's own screens read as interface text: the design system's
        // sans, not the game's pixel face (which the in-game overlays keep).
        let mut ui = Ui::mobile(&gui.atlas, &mut b, (0.0, 0.0)).sans();
        // Keep ui.w and ui.h synchronized with Launcher::ui_density(). When the soft keyboard is
        // active, compute ime_top_dp and bias scroll offsets / modal Y positions instead of shrinking ui.h.
        let ime_top_dp = if self.catalog.editing.is_some() {
            crate::native_ime::viewport_bottom()
                .map(|bottom_px| (bottom_px as f32 / ui.density).clamp(110.0, ui.h))
        } else {
            None
        };
        let (w, h) = (ui.w, ui.h);
        // A list the finger threw keeps gliding after it lifts.
        if let Some(fling) = &mut self.fling {
            match self.list_view {
                Some([_, _, maximum]) => {
                    if !fling.step(&mut self.catalog.scroll, maximum) {
                        self.fling = None;
                    }
                }
                None => self.fling = None,
            }
        }
        // The window floats on the plain purple-navy backdrop of the reference:
        // #1C172E at the top, #1D132C through the middle, #14121C at the bottom.
        ui.fill_gradient(
            0.0,
            0.0,
            w,
            h,
            horizon_client::ui_theme::GradientDirection::Vertical,
            color::hex(0x1C172E, 255),
            color::hex(0x14121C, 255),
            Some((0.62, color::hex(0x1D132C, 255))),
            24,
        );

        // ---- Top bar: the social row, the live status pills, the bell badges and
        // the window buttons, as the start screen design has them ----
        let rail_w = 56.0;
        let bar_y = 13.0;
        let mut bx = rail_w + 14.0;
        for icon in [Icon::Close, Icon::Play, Icon::Monitor, Icon::Share, Icon::ArrowRight] {
            ui.icon(icon, bx, bar_y + 7.0, 13.0, color::with_alpha(my3_text(), 0.55));
            // Each one opens the same small panel of links under the row.
            self.targets
                .push(([bx - 4.0, bar_y, 21.0, 28.0], Action::ToggleSocialMenu));
            bx += 22.0;
        }
        bx += 8.0;
        let players = "1265 players online right now";
        let pw = ui.measure(Face::Medium, 11.0, players) + 36.0;
        if bx + pw < w - 220.0 {
            let pill = [bx, bar_y, pw, 28.0];
            ui.rounded(pill[0], pill[1], pill[2], pill[3], 14.0, color::with_alpha(nex_secondary(), 0.92));
            ui.stroke_rounded(pill[0], pill[1], pill[2], pill[3], 14.0, 1.0, color::with_alpha(my3_border(), 0.8));
            ui.rounded(pill[0] + 12.0, pill[1] + 11.0, 7.0, 7.0, 3.5, color::hex(0x3EDC74, 255));
            ui.text(Face::Medium, 11.0, pill[0] + 26.0, pill[1] + 8.0, my3_text(), players);
            bx += pw + 8.0;
        }
        let premium = "Premium Profile";
        let pw2 = ui.measure(Face::Medium, 11.0, premium) + 46.0;
        if bx + pw2 < w - 150.0 {
            let p2 = [bx, bar_y, pw2, 28.0];
            ui.rounded(p2[0], p2[1], p2[2], p2[3], 14.0, color::with_alpha(color::hex(0x7C3AED, 255), 0.20));
            ui.stroke_rounded(p2[0], p2[1], p2[2], p2[3], 14.0, 1.0, color::with_alpha(color::hex(0x8B5CF6, 255), 0.60));
            let sx = p2[0] + 16.0;
            let sy = p2[1] + 14.0;
            ui.fill(sx - 1.0, sy - 5.0, 2.0, 10.0, color::hex(0xE879F9, 255));
            ui.fill(sx - 5.0, sy - 1.0, 10.0, 2.0, color::hex(0xE879F9, 255));
            ui.text(Face::Medium, 11.0, p2[0] + 30.0, p2[1] + 8.0, color::hex(0xF5D0FE, 255), premium);
            self.targets.push((p2, Action::Account));
        }
        // The bells with their badges, then the window buttons.
        let mut rx = w - 14.0 - 24.0;
        let close = [rx, bar_y + 2.0, 24.0, 24.0];
        ui.icon(Icon::Close, close[0] + 5.0, close[1] + 5.0, 14.0, color::with_alpha(my3_text(), 0.7));
        self.targets.push((close, Action::RequestExit));
        rx -= 26.0;
        let minimise = [rx, bar_y + 2.0, 24.0, 24.0];
        ui.fill(minimise[0] + 5.0, minimise[1] + 12.0, 14.0, 2.0, color::with_alpha(my3_text(), 0.7));
        rx -= 34.0;
        // One plain bell, no count badge; it opens the notifications panel.
        let bell = [rx, bar_y + 2.0, 26.0, 26.0];
        draw_bell_glyph(
            &mut ui,
            bell[0] + 13.0,
            bell[1] + 12.0,
            15.0,
            color::with_alpha(my3_text(), 0.78),
        );
        self.targets.push((bell, Action::ToggleNotifications));

        // ---- Icon rail: the seven pages as icons, the mockup's narrow column ----
        // The active page is a filled accent tile; Settings keeps the foot of
        // the rail, where the mockup puts its gear.
        let rail_w = 56.0;
        let rail_top = 54.0;
        ui.fill(
            rail_w,
            rail_top,
            1.0,
            (h - rail_top).max(0.0),
            color::with_alpha(my3_border(), 0.55),
        );
        let item_h = 40.0;
        let item_gap = 6.0;
        let nav_pages: Vec<Page> = Page::ALL
            .into_iter()
            .filter(|p| *p != Page::Settings)
            .collect();
        // A phone in landscape is short: the slots squeeze up so the Settings
        // tile keeps its place at the foot of the rail instead of running off it.
        let foot_h = item_h + 12.0;
        let step = ((h - rail_top - 12.0 - foot_h - 8.0) / nav_pages.len() as f32)
            .clamp(30.0, item_h + item_gap);
        let tile_h = (step - 4.0).min(item_h);
        let mut slots: Vec<(Page, f32)> = Vec::new();
        let mut item_y = rail_top + 12.0;
        for page in nav_pages {
            slots.push((page, item_y));
            item_y += step;
        }
        slots.push((Page::NexSettings, (h - foot_h).max(item_y)));
        let target_nav_y = slots
            .iter()
            .find(|(page, _)| *page == self.catalog.page)
            .map_or(rail_top + 12.0, |(_, y)| *y);
        let has_any_modal = self.catalog.project_modal.is_some()
            || self.catalog.fm_modal.is_some()
            || self.chooser.is_some()
            || self.login.visible
            || self.exit_confirmation
            || self.quick_menu
            || self.logout_confirm
            || self.notifications
            || self.social_menu;
        self.anim.step(
            self.catalog.page,
            self.catalog.settings_category,
            target_nav_y,
            has_any_modal,
            self.catalog.sections,
            // The press state lives as long as the finger is down; after that it
            // ramps back to zero so the release fades instead of snapping.
            self.press_rect.is_some() && (self.touch_down || self.mouse_down),
        );

        let (cursor_x, cursor_y) = ui.cursor;
        let mut hovered: Option<(&'static str, f32)> = None;
        for (page, slot_y) in slots {
            let selected = page == self.catalog.page;
            let rect = [6.0, slot_y, rail_w - 12.0, tile_h];
            if selected {
                ui.rounded(rect[0], rect[1], rect[2], rect[3], 10.0, nex_primary());
            }
            let ink = if selected { my3_on_accent() } else { my3_muted() };
            if page == Page::NexSettings {
                // The mockup puts a sun at the foot of the rail: appearance.
                draw_sun_glyph(
                    &mut ui,
                    rect[0] + rect[2] * 0.5,
                    rect[1] + tile_h * 0.5,
                    9.0,
                    ink,
                );
            } else {
                ui.icon(
                    page_icon(page),
                    rect[0] + (rect[2] - 19.0) * 0.5,
                    rect[1] + (tile_h - 19.0) * 0.5,
                    19.0,
                    ink,
                );
            }
            self.targets.push((rect, Action::Page(page)));
            if cursor_x >= rect[0]
                && cursor_x <= rect[0] + rect[2]
                && cursor_y >= rect[1]
                && cursor_y <= rect[1] + rect[3]
            {
                hovered = Some((page.name(), slot_y));
            }
        }
        // A phone has no pointer to hover with, so the rail leans on its icons
        // alone; a mouse names the page it is over.
        if let Some((name, slot_y)) = hovered {
            let label_w = ui.measure(Face::Medium, 11.5, name) + 20.0;
            let (lx, ly) = (rail_w + 8.0, slot_y + 10.0);
            ui.rounded(lx, ly, label_w, 22.0, 6.0, nex_secondary());
            ui.stroke_rounded(lx, ly, label_w, 22.0, 6.0, 1.5, my3_border());
            ui.text(Face::Medium, 11.5, lx + 10.0, ly + 4.0, my3_text(), name);
        }

        // ---- Main Content Area (responsive padding for narrow portrait, phone & tablet) ----
        let content_gap = if w < 440.0 { 12.0 } else { 20.0 };
        let content_x = rail_w + content_gap;
        let content_w = (w - content_x - content_gap).max(160.0);
        let compact = content_w < 430.0;

        let page = self.catalog.page;
        let slide_y = self.anim.page_slide * 0.35;
        ui.set_stagger_transition(self.anim.page_fade, content_x, 52.0);

        // When any catalog item (Mod, Pack, Shader) is downloading/installing, take the entire
        // middle screen to show the MY3 downloading view with Speed, ETA, and Steps.
        if let Some((source_id, _)) = self
            .catalog
            .downloading
            .as_ref()
            .filter(|_| self.catalog.busy())
        {
            let frac = self.catalog.progress_fraction().clamp(0.0, 1.0);
            self.anim.progress_smooth += (frac - self.anim.progress_smooth) * 0.25;
            let smooth_frac = self.anim.progress_smooth.clamp(0.04, 1.0);
            let total_mib = f64::from(self.catalog.downloading_size_mib.max(1.0));
            let done_mib = (total_mib * f64::from(frac)).clamp(0.0, total_mib);
            let title = if self.catalog.downloading_title.is_empty() {
                "Downloading add-on...".to_owned()
            } else {
                format!("Installing {}", self.catalog.downloading_title)
            };
            let sub_left = format!(
                "Minecraft 26.3 • {} • Profile {}",
                source_id.label(),
                self.catalog.config.profile + 1
            );
            let sub_right = format!("{done_mib:.1} / {total_mib:.1} MiB ({:.0}%)", frac * 100.0);
            let stage = self.catalog.progress_stage();
            let step_idx = if frac < 0.15 {
                0
            } else if frac < 0.72 {
                1
            } else if frac < 0.92 {
                2
            } else {
                3
            };
            draw_my3_progress_view(
                &mut ui,
                &mut self.targets,
                content_x,
                content_w,
                h,
                &title,
                &sub_left,
                &sub_right,
                &self.catalog.transfer.speed_label(),
                &self.catalog.transfer.eta_label(done_mib, total_mib),
                step_idx,
                &["Resolve", "Download", "Verify", "Install"],
                smooth_frac,
                self.anim.shimmer_phase,
                &stage,
                self.catalog.is_paused(),
                Action::PauseCatalogDownload,
                Action::CancelCatalogDownload,
            );
        } else if page == Page::Play {
            use horizon_client::official_install::InstallStage;
            let installed = horizon_client::official_install::ready(&self.home);
            let installing = self.worker.is_some();
            let progress = *self
                .install
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if installing {
                let current = InstallStage::ALL
                    .iter()
                    .position(|s| *s == progress.stage)
                    .unwrap_or(0);
                let fraction = if progress.total > 0 {
                    progress.done as f32 / progress.total as f32
                } else {
                    0.0
                };
                let overall = ((current as f32 + fraction.clamp(0.0, 1.0)) / 6.0).clamp(0.02, 1.0);
                self.anim.progress_smooth += (overall - self.anim.progress_smooth) * 0.25;
                let smooth_overall = self.anim.progress_smooth.clamp(0.02, 1.0);
                let (done_mib, total_mib) =
                    if progress.stage == InstallStage::Download && progress.total > 0 {
                        (
                            progress.done as f64 / 1_048_576.0,
                            progress.total as f64 / 1_048_576.0,
                        )
                    } else {
                        (55.3 * f64::from(overall), 55.3)
                    };
                let paused = self.install_paused.load(Ordering::Relaxed);
                self.install_transfer.observe(done_mib, paused);
                let sub_left = format!(
                    "Minecraft 26.3 • Profile {}",
                    self.catalog.config.profile + 1
                );
                let sub_right = format!(
                    "{done_mib:.1} / {total_mib:.1} MiB ({:.0}%)",
                    overall * 100.0
                );
                let stage_text = match progress.stage {
                    InstallStage::Download => "Downloading Java Edition 26.3 client.jar",
                    other => other.label(),
                };
                draw_my3_progress_view(
                    &mut ui,
                    &mut self.targets,
                    content_x,
                    content_w,
                    h,
                    "Getting your game ready",
                    &sub_left,
                    &sub_right,
                    &self.install_transfer.speed_label(),
                    &self.install_transfer.eta_label(done_mib, total_mib),
                    current,
                    &[
                        "Manifest",
                        "Metadata",
                        "Client JAR",
                        "Verify",
                        "Extract",
                        "Ready",
                    ],
                    smooth_overall,
                    self.anim.shimmer_phase,
                    stage_text,
                    paused,
                    Action::PauseInstall,
                    Action::CancelInstall,
                );
            } else {
                self.draw_play_nex(
                    &mut ui,
                    content_x,
                    content_w,
                    h,
                    58.0 + slide_y,
                    installed,
                    compact,
                );
            }
        } else if page == Page::Account {
            self.draw_account_page(&mut ui, content_x, 58.0 + slide_y, content_w, h);
        } else if page == Page::Friends {
            self.draw_friends_page(&mut ui, content_x, 58.0 + slide_y, content_w, h);
        } else if page == Page::News {
            self.draw_news_page(&mut ui, content_x, 58.0 + slide_y, content_w, h);
        } else if page == Page::NexSettings {
            self.draw_nex_settings_page(&mut ui, content_x, 58.0 + slide_y, content_w, h);
        } else if page == Page::Skins {
            self.wardrobe.draw(
                &mut ui,
                &mut self.targets,
                self.catalog.scroll,
                content_x,
                content_w,
                62.0 + slide_y,
            );
            self.list_view = Some(self.wardrobe.view);
            self.catalog.scroll = self.catalog.scroll.min(self.wardrobe.view[2]);
        } else if page.is_catalog() {
            let header_y = 62.0 + slide_y;
            ui.text(
                Face::SemiBold,
                19.0,
                content_x,
                header_y,
                my3_text(),
                if page == Page::Mods {
                    "Mods"
                } else if page == Page::Shaders {
                    "Shader Packs"
                } else {
                    "Resource Packs"
                },
            );
            if page == Page::Shaders {
                use crate::shader_catalog::Origin;
                let seg_w = 104.0;
                let group_x = content_x + content_w - seg_w * 2.0 - 3.0;
                for (i, origin) in [Origin::Horizon, Origin::Modrinth].into_iter().enumerate() {
                    let rx = group_x + i as f32 * (seg_w + 3.0);
                    let rect = [rx, header_y - 2.0, seg_w, 30.0];
                    let active = self.catalog.config.shader_source == origin;
                    ui.m3_connected_segment(
                        rect,
                        i,
                        2,
                        origin.source().label(),
                        active,
                        Some(Icon::Shaders),
                    );
                    self.targets.push((rect, Action::ShaderSource(origin)));
                }
            }

            // Search bar + Search button + Open folder / Import file pills
            let search_y = 98.0 + slide_y;
            let search_btn_w = 98.0;
            let field_w = (content_w - search_btn_w - 8.0).max(120.0);
            let search_hint = if page == Page::Mods {
                "Search mods or paste .hmod HTTPS link..."
            } else {
                "Search catalog..."
            };
            let search_rect = ui.text_field(
                content_x,
                search_y,
                field_w,
                36.0,
                "",
                &self.catalog.query,
                search_hint,
                self.catalog.editing == Some("search"),
            );
            self.targets.push((search_rect, Action::Field("search")));

            button(
                &mut ui,
                &mut self.targets,
                [content_x + field_w + 8.0, search_y, search_btn_w, 36.0],
                if page == Page::Mods && self.catalog.query.trim().starts_with("https://") {
                    "Import .hmod"
                } else {
                    "Search"
                },
                Action::Search,
                true,
            );

            let kind = match page {
                Page::Mods => horizon_client::content_files::Kind::Mods,
                Page::Shaders => horizon_client::content_files::Kind::Shaders,
                _ => horizon_client::content_files::Kind::Packs,
            };
            let sub_y = 140.0 + slide_y;
            button(
                &mut ui,
                &mut self.targets,
                [content_x, sub_y, 118.0, 36.0],
                "Open folder",
                Action::OpenFolder(kind),
                false,
            );
            button(
                &mut ui,
                &mut self.targets,
                [content_x + 126.0, sub_y, 118.0, 36.0],
                "Import file",
                Action::Import(kind),
                false,
            );
            if !compact {
                let status_line = self.error.as_deref().unwrap_or(&self.catalog.status);
                let fitted_status = ui.fit_text(
                    Face::Regular,
                    12.5,
                    status_line,
                    (content_w - 248.0).max(60.0),
                );
                ui.text(
                    Face::Regular,
                    12.5,
                    content_x + 246.0,
                    sub_y + 5.0,
                    my3_muted(),
                    &fitted_status,
                );
            }

            let bundled: Vec<_> = if page == Page::Mods {
                let query = self.catalog.query.trim().to_lowercase();
                horizon_client::mod_list::ANDROID_BUNDLED
                    .into_iter()
                    .filter(|(id, title, _)| {
                        query.is_empty()
                            || id.contains(&query)
                            || title.to_lowercase().contains(&query)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let catalog_rows: Vec<_> = self
                .catalog
                .results
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    !(page == Page::Mods
                        && p.source == crate::browser::SourceId::Horizon
                        && horizon_client::mod_list::ANDROID_BUNDLED
                            .iter()
                            .any(|(id, _, _)| *id == p.id))
                })
                .collect();
            let is_horizon_paged = page == Page::Mods
                || (page == Page::Shaders
                    && self.catalog.config.shader_source == crate::shader_catalog::Origin::Horizon);
            let total_horizon_items = bundled.len() + catalog_rows.len();
            let total_pages = if is_horizon_paged {
                total_horizon_items
                    .div_ceil(crate::catalog::CATALOG_PAGE_SIZE)
                    .max(1)
            } else {
                1
            };
            if is_horizon_paged {
                let max_offset = (total_pages - 1) * crate::catalog::CATALOG_PAGE_SIZE;
                if self.catalog.offset > max_offset {
                    self.catalog.offset = max_offset;
                }
            }
            let page_start = if is_horizon_paged {
                self.catalog.offset.min(total_horizon_items)
            } else {
                0
            };
            let page_end = if is_horizon_paged {
                (page_start + crate::catalog::CATALOG_PAGE_SIZE).min(total_horizon_items)
            } else {
                catalog_rows.len().min(crate::catalog::CATALOG_PAGE_SIZE)
            };
            let bundled_start = page_start.min(bundled.len());
            let bundled_end = page_end.min(bundled.len());
            let page_bundled = &bundled[bundled_start..bundled_end];
            let cat_start = page_start.saturating_sub(bundled.len()).min(catalog_rows.len());
            let cat_end = page_end.saturating_sub(bundled.len()).min(catalog_rows.len());
            let page_catalog_rows = &catalog_rows[cat_start..cat_end];

            let row_h = 82.0;
            let row_count = page_bundled.len() + page_catalog_rows.len();
            let top = 184.0 + slide_y;
            let bottom = h - 50.0;
            self.catalog.scroll = self
                .catalog
                .scroll
                .clamp(0.0, (row_count as f32 * row_h - (bottom - top)).max(0.0));
            self.list_view = Some([
                top,
                bottom,
                (row_count as f32 * row_h - (bottom - top)).max(0.0),
            ]);

            let fallback_icon = page_icon(page);
            ui.set_clip(Some([
                content_x - 2.0,
                top,
                content_w + 4.0,
                (bottom - top).max(1.0),
            ]));

            for (row, (id, title, description)) in page_bundled.iter().enumerate() {
                let y = top + row as f32 * row_h - self.catalog.scroll;
                let enabled = self.catalog.bundled_enabled.contains(*id);
                let card_rect = [content_x, y, content_w - 122.0, 74.0];
                let btn_rect = [content_x + content_w - 114.0, y + 16.0, 102.0, 42.0];
                self.list_targets
                    .push((card_rect, Action::OpenBundledProject(id)));
                self.list_targets
                    .push((btn_rect, Action::ToggleBundled(id)));
                if y + 74.0 < top || y > bottom {
                    continue;
                }
                ui.rounded(content_x, y, content_w, 74.0, 8.0, nex_card());
                ui.stroke_rounded(
                    content_x,
                    y,
                    content_w,
                    74.0,
                    8.0,
                    2.0,
                    if enabled { nex_primary() } else { nex_border() },
                );

                // Project icon: fetched Modrinth PFP if available, else MY3 vector icon badge.
                let drawn_icon = if let Some((iw, ih, rgba)) = self.catalog.icons.get(*id) {
                    ui.image(id, *iw, *ih, rgba, content_x + 10.0, y + 10.0, 44.0, 44.0)
                } else {
                    false
                };
                if !drawn_icon {
                    ui.rounded(
                        content_x + 10.0,
                        y + 10.0,
                        44.0,
                        44.0,
                        12.0,
                        my3_accent_soft(),
                    );
                    ui.icon(
                        fallback_icon,
                        content_x + 21.0,
                        y + 21.0,
                        22.0,
                        nex_primary(),
                    );
                }

                // Badge chip ("Built-in • Tap for info")
                let text_max = (content_w - 190.0).max(80.0);
                let fitted_title = ui.fit_text(Face::SemiBold, 15.0, title, text_max);
                let rich_desc = self
                    .catalog
                    .enriched_summaries
                    .get(*id)
                    .map_or(*description, String::as_str);
                let summary = ui.fit_text(Face::Regular, 12.5, rich_desc, text_max);
                ui.text(
                    Face::SemiBold,
                    15.0,
                    content_x + 64.0,
                    y + 8.0,
                    my3_text(),
                    &fitted_title,
                );
                ui.text(
                    Face::Regular,
                    12.5,
                    content_x + 64.0,
                    y + 28.0,
                    my3_muted(),
                    &summary,
                );
                ui.text(
                    Face::Medium,
                    11.8,
                    content_x + 64.0,
                    y + 50.0,
                    nex_primary(),
                    "Nex Built-in • Tap for details & versions",
                );
                if let Some(c) = ui.clip_rect(card_rect) {
                    self.targets.push((c, Action::OpenBundledProject(id)));
                }
                button(
                    &mut ui,
                    &mut self.targets,
                    btn_rect,
                    if enabled { "Installed" } else { "Install" },
                    Action::ToggleBundled(id),
                    !enabled,
                );
            }

            for (row, &(i, p)) in page_catalog_rows.iter().enumerate() {
                let y = top + (row + page_bundled.len()) as f32 * row_h - self.catalog.scroll;
                let download = self.catalog.download_label(p);
                let card_rect = [content_x, y, content_w - 122.0, 74.0];
                let btn_rect = [content_x + content_w - 114.0, y + 16.0, 102.0, 42.0];
                self.list_targets.push((card_rect, Action::OpenProject(i)));
                if download.is_none() {
                    self.list_targets.push((btn_rect, Action::Install(i)));
                }
                if y + 74.0 < top || y > bottom {
                    continue;
                }
                ui.rounded(content_x, y, content_w, 74.0, 8.0, nex_card());
                ui.stroke_rounded(content_x, y, content_w, 74.0, 8.0, 2.0, nex_border());

                // Project icon: fetched RGBA icon if ready, else MY3 vector icon badge.
                let drawn_icon = if let Some((iw, ih, rgba)) = self.catalog.icons.get(&p.id) {
                    ui.image(
                        &p.id,
                        *iw,
                        *ih,
                        rgba,
                        content_x + 10.0,
                        y + 10.0,
                        44.0,
                        44.0,
                    )
                } else {
                    false
                };
                if !drawn_icon {
                    ui.rounded(
                        content_x + 10.0,
                        y + 10.0,
                        44.0,
                        44.0,
                        12.0,
                        my3_accent_soft(),
                    );
                    ui.icon(
                        fallback_icon,
                        content_x + 21.0,
                        y + 21.0,
                        22.0,
                        nex_primary(),
                    );
                }

                let text_max = (content_w - 190.0).max(80.0);
                let title = ui.fit_text(Face::SemiBold, 15.0, &p.title, text_max);
                let rich_summary = self
                    .catalog
                    .enriched_summaries
                    .get(&p.id)
                    .map_or(p.summary.as_str(), String::as_str);
                let summary = ui.fit_text(Face::Regular, 12.5, rich_summary, text_max);
                ui.text(
                    Face::SemiBold,
                    15.0,
                    content_x + 64.0,
                    y + 8.0,
                    my3_text(),
                    &title,
                );
                ui.text(
                    Face::Regular,
                    12.5,
                    content_x + 64.0,
                    y + 28.0,
                    my3_muted(),
                    &summary,
                );
                let meta_tag = if p.downloads > 0 {
                    format!(
                        "{} • {} downloads • Tap for versions & screenshots",
                        p.source.label(),
                        format_downloads(p.downloads)
                    )
                } else {
                    format!(
                        "{} • Tap for versions, description & screenshots",
                        p.source.label()
                    )
                };
                let fitted_meta = ui.fit_text(Face::Medium, 11.8, &meta_tag, text_max);
                ui.text(
                    Face::Medium,
                    11.8,
                    content_x + 64.0,
                    y + 50.0,
                    nex_primary(),
                    &fitted_meta,
                );
                if let Some(c) = ui.clip_rect(card_rect) {
                    self.targets.push((c, Action::OpenProject(i)));
                }

                if let Some(state) = download {
                    ui.rounded(
                        btn_rect[0],
                        btn_rect[1],
                        btn_rect[2],
                        btn_rect[3],
                        19.0,
                        nex_secondary(),
                    );
                    ui.icon(
                        Icon::Check,
                        btn_rect[0] + 10.0,
                        btn_rect[1] + 11.0,
                        15.0,
                        nex_primary(),
                    );
                    ui.text(
                        Face::Medium,
                        13.0,
                        btn_rect[0] + 28.0,
                        btn_rect[1] + 9.0,
                        my3_text(),
                        &state,
                    );
                    if let Some(c) = ui.clip_rect(btn_rect) {
                        self.targets.push((c, Action::OpenProject(i)));
                    }
                } else {
                    button(
                        &mut ui,
                        &mut self.targets,
                        btn_rect,
                        self.catalog.install_button(p),
                        Action::Install(i),
                        true,
                    );
                }
            }

            ui.set_clip(None);
            let pager_y = h - 46.0;
            let has_prev = self.catalog.offset >= crate::catalog::CATALOG_PAGE_SIZE;
            let has_next = if is_horizon_paged {
                self.catalog.offset + crate::catalog::CATALOG_PAGE_SIZE < total_horizon_items
            } else {
                self.catalog.results.len() >= crate::catalog::CATALOG_PAGE_SIZE
            };
            button(
                &mut ui,
                &mut self.targets,
                [content_x, pager_y, 106.0, 38.0],
                "Previous",
                Action::Previous,
                has_prev,
            );
            button(
                &mut ui,
                &mut self.targets,
                [content_x + 114.0, pager_y, 106.0, 38.0],
                "Next",
                Action::Next,
                has_next,
            );
            let page_num = (self.catalog.offset / crate::catalog::CATALOG_PAGE_SIZE) + 1;
            let page_info = if is_horizon_paged {
                let shown_first = if total_horizon_items == 0 {
                    0
                } else {
                    page_start + 1
                };
                format!(
                    "Page {page_num} of {total_pages}  •  Showing {shown_first}–{page_end} of {total_horizon_items}"
                )
            } else {
                format!("Page {page_num}  •  {} per page", crate::catalog::CATALOG_PAGE_SIZE)
            };
            let fitted_page_info = ui.fit_text(
                Face::Medium,
                12.5,
                &page_info,
                (content_w - 226.0).max(60.0),
            );
            ui.text(
                Face::Medium,
                12.5,
                content_x + 222.0,
                pager_y + 7.0,
                my3_muted(),
                &fitted_page_info,
            );
        } else if page == Page::Compiler {
            self.draw_compiler_page(&mut ui, content_x, content_w, h, compact, slide_y);
        } else if page == Page::Installed {
            self.draw_installed(&mut ui, content_x, content_w, h, compact, slide_y);
        } else {
            self.draw_settings_page(
                &mut ui, content_x, content_w, h, compact, slide_y, ime_top_dp,
            );
        }

        // Bottom status strip when not in a full-screen progress dialog.
        let in_progress_dialog = (page == Page::Play && self.worker.is_some())
            || (self.catalog.downloading.is_some() && self.catalog.busy());
        if !in_progress_dialog {
            let show_corner_links = page == Page::Settings
                && self.catalog.settings_category == SettingsCategory::Overview;
            let status = self.error.as_deref().unwrap_or(&self.catalog.status).to_owned();
            let is_error = self.error.is_some();
            if !status.is_empty() && !page.is_catalog() {
                let max_snack_w = if show_corner_links {
                    (content_w - 224.0).max(120.0)
                } else {
                    content_w.max(160.0)
                };
                let snack_w = max_snack_w.min(460.0);
                let snack_x = content_x + (content_w - snack_w) * 0.5;
                self.draw_status_toast(&mut ui, snack_x, 62.0, snack_w, &status, is_error);
            }
            if show_corner_links {
                button(
                    &mut ui,
                    &mut self.targets,
                    [w - 118.0, h - 38.0, 92.0, 28.0],
                    "GitHub",
                    Action::Repository,
                    false,
                );
                button(
                    &mut ui,
                    &mut self.targets,
                    [w - 222.0, h - 38.0, 96.0, 28.0],
                    "Discord",
                    Action::Discord,
                    false,
                );
            }
        }

        ui.set_stagger_transition(1.0, 0.0, 0.0);
        // Material You 3 Project Detail Modal (Versions, Modrinth Description, Gallery Screenshots)
        if self.catalog.project_modal.is_some() {
            self.draw_project_modal(&mut ui, w, h);
        }

        if self.login.visible {
            self.list_targets.clear();
            self.list_view = None;
            self.login.draw(
                &mut ui,
                &mut self.targets,
                &self.catalog.config.name,
                self.catalog.editing,
                self.anim.modal_anim,
            );
        }
        if let Some(chooser) = &mut self.chooser {
            chooser.draw(&mut ui, &mut self.targets, self.anim.modal_anim);
            self.list_targets = chooser.navigation(ui.w);
            self.list_view = Some(chooser.viewport(ui.h));
        }
        if let Some([top, bottom, maximum]) = self.list_view
            && maximum > 0.0
            && bottom > top
            && self.catalog.project_modal.is_none()
        {
            let scroll = self
                .chooser
                .as_ref()
                .map_or(self.catalog.scroll, |c| c.scroll);
            let height = bottom - top;
            let thumb = (height * height / (height + maximum)).max(20.0).min(height);
            let y = top + (height - thumb) * (scroll / maximum).clamp(0.0, 1.0);
            // The bar sits on the right edge of the list it belongs to, not of
            // the screen: the Play screen's server list is one column of two.
            let bar_x = self.list_view_x.map_or(w, |[_, right]| right) - 10.0;
            ui.rounded(bar_x, top, 4.0, height, 2.0, my3_border());
            ui.rounded(bar_x, y, 4.0, thumb, 2.0, my3_muted());
        }
        if self.catalog.fm_modal.is_some() {
            self.draw_fm_modal(&mut ui, w, h, ime_top_dp);
        }
        if let Some((_, ref dup_name, _)) = self.catalog.duplicate_preset_confirm.clone() {
            self.targets.clear();
            self.list_targets.clear();
            self.list_view = None;
            ui.rounded(
                0.0,
                0.0,
                w,
                h,
                0.0,
                horizon_client::hud::rgba(4, 5, 10, 210),
            );
            let mw = (w - 32.0).clamp(300.0, 440.0);
            let mh = 200.0;
            let mx = (w - mw) * 0.5;
            let my = (h - mh) * 0.5;
            ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
            ui.stroke_rounded(mx, my, mw, mh, 10.0, 2.0, nex_primary());
            ui.text(
                Face::SemiBold,
                16.5,
                mx + 20.0,
                my + 18.0,
                my3_text(),
                "Replace Existing Control Preset?",
            );
            let line1 = format!(
                "A control preset named '{}' already exists.",
                dup_name
            );
            let fitted1 = ui.fit_text(Face::Regular, 12.0, &line1, mw - 40.0);
            ui.text(
                Face::Regular,
                12.0,
                mx + 20.0,
                my + 52.0,
                my3_muted(),
                &fitted1,
            );
            let line2 = "Duplicate names are not allowed. Save to replace the current one?";
            let fitted2 = ui.fit_text(Face::Regular, 11.5, line2, mw - 40.0);
            ui.text(
                Face::Regular,
                11.5,
                mx + 20.0,
                my + 76.0,
                my3_muted(),
                &fitted2,
            );
            let bw = (mw - 52.0) * 0.5;
            button(
                &mut ui,
                &mut self.targets,
                [mx + 20.0, my + mh - 58.0, bw, 44.0],
                "Save",
                Action::ConfirmReplaceDuplicatePreset,
                true,
            );
            button(
                &mut ui,
                &mut self.targets,
                [mx + 32.0 + bw, my + mh - 58.0, bw, 44.0],
                "Cancel",
                Action::CancelReplaceDuplicatePreset,
                false,
            );
        }
        if self.diagnostics_modal_open {
            self.draw_diagnostics_summary_modal(&mut ui, w, h);
        }
        // Each overlay eases open and, just as importantly, eases closed: it is
        // still drawn while its own value drains back to zero.
        let dt = self.anim.dt;
        let step = |cur: f32, open: bool| {
            let target = if open { 1.0 } else { 0.0 };
            cur + (target - cur) * (dt * 16.0).min(1.0)
        };
        self.anim.social_t = step(self.anim.social_t, self.social_menu);
        self.anim.notes_t = step(self.anim.notes_t, self.notifications);
        self.anim.quick_t = step(self.anim.quick_t, self.quick_menu);
        self.anim.logout_t = step(self.anim.logout_t, self.logout_confirm);
        if self.anim.social_t > 0.01 {
            self.list_targets.clear();
            self.list_view = None;
            if !self.social_menu {
                self.targets.clear();
            }
            self.draw_social_menu(&mut ui, w, h);
        }
        if self.anim.notes_t > 0.01 {
            self.list_targets.clear();
            self.list_view = None;
            if !self.notifications {
                self.targets.clear();
            }
            self.draw_notifications(&mut ui, w, h);
        }
        if self.anim.quick_t > 0.01 {
            self.targets.clear();
            self.list_targets.clear();
            self.list_view = None;
            self.draw_quick_menu(&mut ui, w, h);
        }
        if self.anim.logout_t > 0.01 {
            self.targets.clear();
            self.list_targets.clear();
            self.list_view = None;
            self.draw_logout_confirm(&mut ui, w, h);
        }
        // The pressed state: a light wash and one accent outline on the control's
        // own rect. The rect never moves or scales while the finger is down, and
        // only the alpha ramps, so the outline cannot flicker, re-rasterize
        // mid-press or shift the layout under it.
        // A tap outside a panel or on the intro presses a dismissal target, whose
        // rect is whatever shape the gap around the panel has. Those are not
        // controls, so they are never drawn as pressed: the check is on the action
        // the finger landed on, not on the size of the rect.
        let backdrop = self.press_action.is_some_and(is_dismissal);
        if let Some([x, y, pw, ph]) = self.press_rect
            && self.anim.press_anim > 0.02
            && !backdrop
        {
            let a = self.anim.press_anim.clamp(0.0, 1.0);
            let rad = (ph * 0.22).clamp(6.0, 10.0);
            ui.rounded(
                x,
                y,
                pw,
                ph,
                rad,
                color::with_alpha(color::hex(0xFFFFFF, 255), 0.10 * a),
            );
            ui.stroke_rounded(
                x,
                y,
                pw,
                ph,
                rad,
                2.0,
                color::with_alpha(nex_primary(), 0.92 * a),
            );
        }
        self.draw_update_fullscreen_ui(&mut ui, w, h);
        if self.exit_confirmation {
            self.targets.clear();
            self.list_targets.clear();
            self.list_view = None;
            let modal_t = self.anim.modal_anim.clamp(0.2, 1.0);
            ui.rounded(
                0.0,
                0.0,
                w,
                h,
                0.0,
                horizon_client::hud::rgba(0, 0, 0, (180.0 * modal_t) as u8),
            );
            let scale_in = 0.94 + 0.06 * modal_t;
            let width = (w - 32.0).min(360.0) * scale_in;
            let x = (w - width) * 0.5;
            let y = (h - 160.0) * 0.5 + (1.0 - modal_t) * 8.0;
            ui.rounded(x, y, width, 168.0, 10.0, nex_secondary());
            ui.stroke_rounded(x, y, width, 168.0, 10.0, 2.0, nex_primary());
            ui.text(
                Face::SemiBold,
                20.0,
                x + 22.0,
                y + 24.0,
                my3_text(),
                "Exit Nex Launcher?",
            );
            let bw = (width - 52.0) * 0.5;
            button(
                &mut ui,
                &mut self.targets,
                [x + 20.0, y + 104.0, bw, 44.0],
                "Cancel",
                Action::Dismiss,
                false,
            );
            button(
                &mut ui,
                &mut self.targets,
                [x + 32.0 + bw, y + 104.0, bw, 44.0],
                "Exit",
                Action::ConfirmExit,
                true,
            );
        }
        if let Some(action) = self.pending_focus.take() {
            self.focus = self.targets.iter().position(|(_, a)| *a == action);
        }
        if self.key_nav
            && let Some(index) = self.focus
            && let Some(([x, y, w, h], _)) = self.targets.get(index)
        {
            ui.stroke_rounded(*x - 2.0, *y - 2.0, *w + 4.0, *h + 4.0, 9.0, 2.0, nex_primary());
            self.cursor = (
                f64::from((x + w / 2.0) * ui.density),
                f64::from((y + h / 2.0) * ui.density),
            );
        }
        // A finger has its own wash (the press highlight above); this one follows
        // the mouse pointer, and a phone's synthetic mouse press would leave it
        // painted on whatever was tapped, forever.
        if !self.touch_pointer
            && (self.mouse_down || self.drag.as_ref().is_some_and(|drag| !drag.moved))
        {
            let point = [
                self.cursor.0 as f32 / ui.density,
                self.cursor.1 as f32 / ui.density,
            ];
            if let Some(([x, y, w, h], _)) = self.targets.iter().rev().find(|(rect, _)| {
                point[0] >= rect[0]
                    && point[0] <= rect[0] + rect[2]
                    && point[1] >= rect[1]
                    && point[1] <= rect[1] + rect[3]
            }) {
                let sc = horizon_client::ui_theme::motion::press_scale(true, 0.0);
                let sw = *w * sc;
                let sh = *h * sc;
                let sx = *x + (*w - sw) * 0.5;
                let sy = *y + (*h - sh) * 0.5;
                let rad = horizon_client::ui_theme::motion::morph_radius(
                    (*h * 0.22).clamp(6.0, 10.0),
                    6.0,
                    4.5,
                    0.0,
                    1.0,
                );
                ui.rounded(
                    sx,
                    sy,
                    sw,
                    sh,
                    rad,
                    horizon_client::hud::rgba(255, 255, 255, 38),
                );
            }
        }
        if self
            .feedback
            .is_some_and(|(_, time)| time.elapsed() >= std::time::Duration::from_millis(260))
        {
            self.feedback = None;
        }
        if !self.mouse_down
            && self.drag.is_none()
            && let Some((action, time)) = self.feedback
            && time.elapsed() < std::time::Duration::from_millis(260)
            && let Some(([x, y, w, h], _)) = self.targets.iter().find(|(_, a)| *a == action)
        {
            let p = (time.elapsed().as_secs_f32() / 0.26).clamp(0.0, 1.0);
            let spring = horizon_client::ui_theme::motion::spring_expressive_spatial(p);
            let fade = (1.0 - horizon_client::ui_theme::motion::spring_expressive_effects(p)).clamp(0.0, 1.0);
            let rad = horizon_client::ui_theme::motion::morph_radius(
                (*h * 0.22).clamp(6.0, 10.0),
                7.0,
                5.0,
                spring,
                1.0 - p,
            );
            // A wash that fades out, with no outline: an outline that outlives
            // the tap reads as a focus box the user cannot clear.
            ui.rounded(
                *x,
                *y,
                *w,
                *h,
                rad,
                horizon_client::hud::rgba(255, 255, 255, (42.0 * fade) as u8),
            );
        }
        crate::documents::draw_ui(&mut ui);
        if !self.anim.intro_done {
            let session_prog = if self.session_worker.is_some() {
                0.30
            } else {
                0.55
            };
            let loading_progress = (0.45f32 + session_prog).clamp(0.0, 1.0);
            if loading_progress >= 0.999 && self.anim.intro_elapsed >= 1.55 {
                self.anim.intro_done = true;
            } else {
                let intro_status = if self.session_worker.is_some() {
                    "Syncing account session & skins..."
                } else if self.catalog.search_worker_active() {
                    "Loading content catalog..."
                } else {
                    ""
                };
                ui.draw_horizon_intro(self.anim.intro_elapsed, loading_progress, intro_status);
                if loading_progress >= 0.999 {
                    self.targets.clear();
                    self.list_targets.clear();
                    self.targets.push(([0.0, 0.0, w, h], Action::SkipIntro));
                }
            }
        }
        ui.finish();

        if !r.render(&game::loading_frame(&b))? && !b.patches.is_empty() {
            // A suspended/lost surface skips the frame, including its glyph
            // uploads. Rebuild them next time instead of caching invisible text.
            horizon_client::ui_theme::reset_atlas();
        }
        Ok(())
    }

    /// Material Design 3 Library & Content Manager with two top sub-views:
    /// View 1: `InstalledSubTab::Library` (Search, Category Filter Pills, Sort, Rich M3 Cards)
    /// View 2: `InstalledSubTab::FileManager` (Real filesystem manager with Back/Forward history,
    /// Breadcrumbs, Multi-select, Copy/Cut/Paste, Import, Export, Rename, New Folder, Delete, Details)
    /// Material 3 Expressive `horizon-port-pack` Native Porting & Compiler Workbench (`Page::Compiler`).
    fn draw_compiler_page(
        &mut self,
        ui: &mut Ui,
        content_x: f32,
        content_w: f32,
        h: f32,
        compact: bool,
        slide_y: f32,
    ) {
        use crate::catalog::CompilerMode;
        use horizon_client::content_files::Kind;

        let header_y = 60.0 + slide_y;
        ui.text(
            Face::SemiBold,
            18.5,
            content_x,
            header_y + 2.0,
            my3_text(),
            if compact {
                "Port Pack Compiler"
            } else {
                "horizon-port-pack & Native Compiler"
            },
        );

        // Top-right 4-segment Material 2026 Connected Button Group for CompilerMode
        let mode_count = CompilerMode::ALL.len();
        let seg_w = if compact { 76.0 } else { 98.0 };
        let group_x = content_x + content_w - seg_w * (mode_count as f32) - (mode_count as f32 - 1.0) * 3.0;
        for (i, mode) in CompilerMode::ALL.into_iter().enumerate() {
            let rx = group_x + i as f32 * (seg_w + 3.0);
            let rect = [rx, header_y - 1.0, seg_w, 30.0];
            let active = self.catalog.compiler_mode == mode;
            ui.m3_connected_segment(
                rect,
                i,
                mode_count,
                mode.label(),
                active,
                Some(Icon::Terminal),
            );
            self.targets.push((rect, Action::SetCompilerMode(mode)));
        }

        // Row 1: Modrinth Slug / URL / File Path Input + "Port & Compile" / "Build Native .so" CTA + "+ Pick .jar"
        let row1_y = 96.0 + slide_y;
        let pick_w = if compact { 88.0 } else { 108.0 };
        let run_w = if compact { 98.0 } else { 122.0 };
        let field_w = (content_w - pick_w - run_w - 14.0).max(100.0);
        let hint = match self.catalog.compiler_mode {
            CompilerMode::JarMod => "Modrinth mod slug/URL (e.g. appleskin) or .jar path...",
            CompilerMode::Modpack => "Modrinth modpack slug/URL or local .mrpack path...",
            CompilerMode::DataPackUpgrade => "Enter 1.21 / 26.2 data pack path to upgrade to 26.3...",
            CompilerMode::NativeSoBuild => "Tap 'Build Native .so' to bundle all active .hmod mods...",
        };
        let query_r = ui.text_field(
            content_x,
            row1_y,
            field_w,
            34.0,
            "",
            &self.catalog.compiler_query,
            hint,
            self.catalog.editing == Some("compiler_query"),
        );
        self.targets.push((query_r, Action::Field("compiler_query")));

        button(
            ui,
            &mut self.targets,
            [content_x + field_w + 7.0, row1_y, run_w, 34.0],
            if self.catalog.compiler_mode == CompilerMode::NativeSoBuild {
                "Build Native .so"
            } else {
                "Port & Compile"
            },
            Action::CompilerRunQuery,
            true,
        );
        button(
            ui,
            &mut self.targets,
            [content_x + field_w + run_w + 14.0, row1_y, pick_w, 34.0],
            "+ Pick .jar",
            Action::Import(Kind::Mods),
            false,
        );

        // Row 2: Live `horizon-port-pack` Diagnostic & Coverage Card
        let diag_y = 138.0 + slide_y;
        let diag_h = 104.0;
        ui.rounded(content_x, diag_y, content_w, diag_h, 8.0, nex_secondary());
        ui.stroke_rounded(content_x, diag_y, content_w, diag_h, 8.0, 2.0, nex_primary());

        if let Some(ref res) = self.catalog.last_port_result {
            let verdict_str = format!("{} • {}", res.loader.to_uppercase(), res.verdict.label());
            let vw = (ui.measure(Face::SemiBold, 11.0, &verdict_str) + 18.0).clamp(76.0, 174.0);
            let vx = content_x + content_w - vw - 12.0;
            ui.rounded(vx, diag_y + 10.0, vw, 24.0, 6.0, my3_accent_soft());
            ui.stroke_rounded(vx, diag_y + 10.0, vw, 24.0, 6.0, 2.0, nex_primary());
            ui.centered_fit(
                Face::SemiBold,
                11.0,
                [vx + 4.0, diag_y + 10.0, vw - 8.0, 24.0],
                nex_primary(),
                &verdict_str,
            );

            let hdr = format!("{} ({} v{})", res.name, res.mod_id, res.version);
            let fit_hdr = ui.fit_text(Face::SemiBold, 14.5, &hdr, (content_w - vw - 36.0).max(80.0));
            ui.text(Face::SemiBold, 14.5, content_x + 14.0, diag_y + 8.0, my3_text(), &fit_hdr);

            let fit_sum = ui.fit_text(Face::Regular, 11.5, &res.summary, content_w - 28.0);
            ui.text(Face::Regular, 11.5, content_x + 14.0, diag_y + 30.0, my3_muted(), &fit_sum);

            // 4 Metric Chips (Blocks, Items, 26.3 Recipes, Hooks/Classes)
            let metrics = [
                format!("Blocks: {}", res.blocks_ported),
                format!("Items: {}", res.items_ported),
                format!("26.3 Recipes: {}", res.recipes_upgraded),
                format!(
                    "Hooks: {} • Classes: {}",
                    res.mapped_hooks.len(),
                    res.classes_scanned
                ),
            ];
            let chip_gap = 6.0;
            let chip_w = ((content_w - 28.0 - chip_gap * 3.0) / 4.0).max(54.0);
            let chip_y = diag_y + 52.0;
            for (idx, m_lbl) in metrics.iter().enumerate() {
                let cx = content_x + 14.0 + idx as f32 * (chip_w + chip_gap);
                ui.rounded(cx, chip_y, chip_w, 24.0, 6.0, nex_card());
                ui.stroke_rounded(cx, chip_y, chip_w, 24.0, 6.0, 2.0, nex_border());
                ui.centered_fit(
                    Face::Medium,
                    11.0,
                    [cx + 3.0, chip_y, chip_w - 6.0, 24.0],
                    mc_diamond_accent(),
                    m_lbl,
                );
            }

            let log_line = self
                .catalog
                .compiler_logs
                .last()
                .map(String::as_str)
                .unwrap_or("Carried over into horizon-mods/ & horizon-native-mods/");
            let fit_log = ui.fit_text(Face::Mono, 11.2, log_line, content_w - 28.0);
            ui.text(Face::Mono, 11.2, content_x + 14.0, diag_y + 80.0, my3_text(), &fit_log);
        } else {
            ui.rounded(content_x + 14.0, diag_y + 12.0, 38.0, 38.0, 10.0, my3_accent_soft());
            ui.icon(Icon::Terminal, content_x + 23.0, diag_y + 21.0, 20.0, nex_primary());
            ui.text(
                Face::SemiBold,
                14.5,
                content_x + 62.0,
                diag_y + 10.0,
                my3_text(),
                "Native horizon-port-pack Pipeline (In-Process Android)",
            );
            let sub = "Carries over 1.21+ blocks, items, fluids, 26.3 recipes, loot tables & worldgen + synthesizes Hook API 415.";
            let fit_sub = ui.fit_text(Face::Regular, 11.5, sub, content_w - 76.0);
            ui.text(Face::Regular, 11.5, content_x + 62.0, diag_y + 31.0, my3_muted(), &fit_sub);

            for (i, line) in self.catalog.compiler_logs.iter().take(2).enumerate() {
                let fit_l = ui.fit_text(Face::Mono, 10.5, line, content_w - 28.0);
                ui.text(
                    Face::Mono,
                    10.5,
                    content_x + 14.0,
                    diag_y + 54.0 + i as f32 * 18.0,
                    nex_primary(),
                    &fit_l,
                );
            }
        }

        // Row 3: Scrollable Local Profile Mods & Port Queue
        let list_top = diag_y + diag_h + 8.0;
        let list_bottom = h - 42.0;
        let mod_items: Vec<(usize, crate::catalog::LocalItem)> = self
            .catalog
            .local
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, item)| item.kind == Kind::Mods)
            .collect();

        let row_h = 58.0;
        let total_h = mod_items.len() as f32 * row_h;
        let max_scroll = (total_h - (list_bottom - list_top)).max(0.0);
        self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
        self.list_view = Some([list_top, list_bottom, max_scroll]);

        ui.set_clip(Some([
            content_x - 2.0,
            list_top,
            content_w + 4.0,
            (list_bottom - list_top).max(1.0),
        ]));
        for (row_idx, (orig_idx, item)) in mod_items.into_iter().enumerate() {
            let y = list_top + row_idx as f32 * row_h - self.catalog.scroll;
            let card_h = 54.0;
            let port_btn_r = [content_x + content_w - 122.0, y + 6.0, 110.0, 42.0];
            self.list_targets
                .push((port_btn_r, Action::CompilerPortLocal(orig_idx)));
            if y + card_h < list_top || y > list_bottom {
                continue;
            }
            ui.rounded(content_x, y, content_w, card_h, 8.0, nex_card());
            ui.stroke_rounded(content_x, y, content_w, card_h, 8.0, 2.0, nex_border());
            ui.rounded(content_x + 10.0, y + 8.0, 36.0, 36.0, 9.0, my3_accent_soft());
            ui.icon(Icon::Mods, content_x + 19.0, y + 17.0, 18.0, nex_primary());

            let max_tw = (content_w - 190.0).max(70.0);
            let fit_t = ui.fit_text(Face::SemiBold, 13.8, &item.title, max_tw);
            ui.text(Face::SemiBold, 13.8, content_x + 56.0, y + 7.0, my3_text(), &fit_t);
            let fit_s = ui.fit_text(Face::Regular, 11.0, &item.subtitle, max_tw);
            ui.text(Face::Regular, 11.0, content_x + 56.0, y + 27.0, my3_muted(), &fit_s);

            button(
                ui,
                &mut self.targets,
                port_btn_r,
                "Port / Inspect",
                Action::CompilerPortLocal(orig_idx),
                true,
            );
        }
        ui.set_clip(None);
    }

    fn draw_installed(
        &mut self,
        ui: &mut Ui,
        content_x: f32,
        content_w: f32,
        h: f32,
        compact: bool,
        slide_y: f32,
    ) {
        use crate::catalog::{InstalledFilter, InstalledSubTab};
        use horizon_client::content_files::Kind;

        let header_y = 60.0 + slide_y;
        ui.text(
            Face::SemiBold,
            19.0,
            content_x,
            header_y + 2.0,
            my3_text(),
            if self.catalog.installed_sub_tab == InstalledSubTab::Library {
                "Content Library"
            } else {
                "Profile File Manager"
            },
        );

        // Top right Material 2026 Connected Button Group (Library vs File Manager)
        let tab_w = if compact { 106.0 } else { 128.0 };
        let lib_rect = [
            content_x + content_w - tab_w * 2.0 - 3.0,
            header_y - 1.0,
            tab_w,
            32.0,
        ];
        let fm_rect = [content_x + content_w - tab_w, header_y - 1.0, tab_w, 32.0];
        ui.m3_connected_segment(
            lib_rect,
            0,
            2,
            "Library",
            self.catalog.installed_sub_tab == InstalledSubTab::Library,
            Some(Icon::Installed),
        );
        self.targets
            .push((lib_rect, Action::SetInstalledSubTab(InstalledSubTab::Library)));
        ui.m3_connected_segment(
            fm_rect,
            1,
            2,
            "File Manager",
            self.catalog.installed_sub_tab == InstalledSubTab::FileManager,
            Some(Icon::Folder),
        );
        self.targets
            .push((fm_rect, Action::SetInstalledSubTab(InstalledSubTab::FileManager)));

        if self.catalog.installed_sub_tab == InstalledSubTab::Library {
            // Row 1: Search filter input + Sort selector + Quick Import CTA
            let row1_y = 96.0 + slide_y;
            let sort_w = if compact { 96.0 } else { 114.0 };
            let imp_w = if compact { 78.0 } else { 94.0 };
            let search_w = (content_w - sort_w - imp_w - 14.0).max(100.0);
            let search_r = ui.text_field(
                content_x,
                row1_y,
                search_w,
                34.0,
                "",
                &self.catalog.installed_query,
                "Search installed mods, packs & shaders...",
                self.catalog.editing == Some("installed_search"),
            );
            self.targets
                .push((search_r, Action::Field("installed_search")));

            let sort_r = [content_x + search_w + 7.0, row1_y, sort_w, 34.0];
            button(
                ui,
                &mut self.targets,
                sort_r,
                self.catalog.installed_sort.label(),
                Action::CycleInstalledSort,
                false,
            );

            let import_kind = match self.catalog.installed_filter {
                InstalledFilter::Mods | InstalledFilter::All => Kind::Mods,
                InstalledFilter::Packs => Kind::Packs,
                InstalledFilter::Shaders => Kind::Shaders,
            };
            let imp_r = [content_x + search_w + sort_w + 14.0, row1_y, imp_w, 34.0];
            button(
                ui,
                &mut self.targets,
                imp_r,
                "+ Import",
                Action::Import(import_kind),
                true,
            );

            // Row 2: Category filter pills (All, Mods, Resource Packs, Shaders)
            let row2_y = 136.0 + slide_y;
            let pill_gap = 6.0;
            let pill_w = ((content_w - pill_gap * 3.0) / 4.0).max(64.0);
            for (i, filter) in InstalledFilter::ALL.into_iter().enumerate() {
                let count = self
                    .catalog
                    .local
                    .iter()
                    .filter(|item| filter.matches(item.kind))
                    .count();
                let lbl = if compact && filter == InstalledFilter::Packs {
                    format!("Packs ({count})")
                } else {
                    format!("{} ({count})", filter.label())
                };
                let pr = [
                    content_x + i as f32 * (pill_w + pill_gap),
                    row2_y,
                    pill_w,
                    28.0,
                ];
                let f_icon = match filter {
                    InstalledFilter::All => Some(Icon::Installed),
                    InstalledFilter::Mods => Some(Icon::Mods),
                    InstalledFilter::Packs => Some(Icon::Packs),
                    InstalledFilter::Shaders => Some(Icon::Shaders),
                };
                ui.m3_filter_chip(
                    pr,
                    &lbl,
                    self.catalog.installed_filter == filter,
                    f_icon,
                );
                self.targets.push((pr, Action::SetInstalledFilter(filter)));
            }

            // Filtered items list
            let q = self.catalog.installed_query.trim().to_lowercase();
            let filtered: Vec<(usize, crate::catalog::LocalItem)> = self
                .catalog
                .local
                .iter()
                .cloned()
                .enumerate()
                .filter(|(_, item)| {
                    self.catalog.installed_filter.matches(item.kind)
                        && (q.is_empty()
                            || item.title.to_lowercase().contains(&q)
                            || item.file.to_lowercase().contains(&q)
                            || item.subtitle.to_lowercase().contains(&q))
                })
                .collect();

            let top = 172.0 + slide_y;
            let bottom = h - 42.0;
            if filtered.is_empty() {
                self.list_view = None;
                let card_h = (bottom - top - 8.0).clamp(110.0, 176.0);
                ui.rounded(content_x, top, content_w, card_h, 10.0, nex_secondary());
                ui.stroke_rounded(content_x, top, content_w, card_h, 10.0, 2.0, my3_border());
                ui.rounded(
                    content_x + 20.0,
                    top + 18.0,
                    42.0,
                    42.0,
                    12.0,
                    my3_accent_soft(),
                );
                ui.icon(
                    Icon::Installed,
                    content_x + 30.0,
                    top + 28.0,
                    22.0,
                    nex_primary(),
                );
                ui.text(
                    Face::SemiBold,
                    16.0,
                    content_x + 74.0,
                    top + 18.0,
                    my3_text(),
                    if self.catalog.local.is_empty() {
                        "No local add-ons installed yet"
                    } else {
                        "No installed add-ons match your filter"
                    },
                );
                ui.hint_line(
                    content_x + 74.0,
                    top + 42.0,
                    (content_w - 92.0).max(80.0),
                    "Import .hmod/.jar mods, .zip resource packs, or shader packs — or browse files in File Manager.",
                    my3_muted(),
                );
                let cta_y = top + card_h - 46.0;
                let cta_w = ((content_w - 56.0) / 3.0).clamp(88.0, 168.0);
                button(
                    ui,
                    &mut self.targets,
                    [content_x + 20.0, cta_y, cta_w, 34.0],
                    "Import Mod",
                    Action::Import(Kind::Mods),
                    true,
                );
                button(
                    ui,
                    &mut self.targets,
                    [content_x + 28.0 + cta_w, cta_y, cta_w, 34.0],
                    "Import Pack",
                    Action::Import(Kind::Packs),
                    false,
                );
                button(
                    ui,
                    &mut self.targets,
                    [content_x + 36.0 + cta_w * 2.0, cta_y, cta_w, 34.0],
                    "File Manager",
                    Action::SetInstalledSubTab(InstalledSubTab::FileManager),
                    false,
                );
                return;
            }

            let row_h = 76.0;
            let total_h = filtered.len() as f32 * row_h;
            let max_scroll = (total_h - (bottom - top)).max(0.0);
            self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
            self.list_view = Some([top, bottom, max_scroll]);

            ui.set_clip(Some([
                content_x - 2.0,
                top,
                content_w + 4.0,
                (bottom - top).max(1.0),
            ]));
            for (row_idx, (orig_idx, item)) in filtered.into_iter().enumerate() {
                let y = top + row_idx as f32 * row_h - self.catalog.scroll;
                let card_h = 68.0;
                let toggle_r = [content_x + content_w - 204.0, y + 14.0, 58.0, 40.0];
                let export_r = [content_x + content_w - 138.0, y + 14.0, 62.0, 40.0];
                let delete_r = [content_x + content_w - 70.0, y + 14.0, 62.0, 40.0];
                self.list_targets
                    .push((toggle_r, Action::ToggleLocal(orig_idx)));
                self.list_targets
                    .push((export_r, Action::ExportLocal(orig_idx)));
                self.list_targets
                    .push((delete_r, Action::DeleteLocal(orig_idx)));

                if y + card_h < top || y > bottom {
                    continue;
                }
                ui.rounded(content_x, y, content_w, card_h, 8.0, nex_card());
                ui.stroke_rounded(
                    content_x,
                    y,
                    content_w,
                    card_h,
                    8.0,
                    2.0,
                    if item.enabled {
                        nex_primary()
                    } else {
                        nex_border()
                    },
                );

                // Left project/mod icon or centered vector icon inside 44x44dp box
                let kind_icon = match item.kind {
                    Kind::Mods => Icon::Mods,
                    Kind::Packs => Icon::Packs,
                    Kind::Shaders => Icon::Shaders,
                };
                let raw_stem = item
                    .file
                    .strip_prefix("horizon-native-mods/")
                    .or_else(|| item.file.strip_prefix("horizon-mods/"))
                    .or_else(|| item.file.strip_prefix("builtin:"))
                    .unwrap_or(&item.file);
                let raw_stem = raw_stem
                    .strip_suffix(".hmod")
                    .or_else(|| raw_stem.strip_suffix(".jar"))
                    .or_else(|| raw_stem.strip_suffix(".hshader"))
                    .or_else(|| raw_stem.strip_suffix(".zip"))
                    .unwrap_or(raw_stem);
                let canon_icon_id = horizon_client::jar_transpiler::sanitize_mod_id(raw_stem);
                let icon_entry = self
                    .catalog
                    .icons
                    .get(&item.file)
                    .map(|v| (item.file.as_str(), v))
                    .or_else(|| {
                        self.catalog
                            .icons
                            .get(raw_stem)
                            .map(|v| (raw_stem, v))
                    })
                    .or_else(|| {
                        self.catalog
                            .icons
                            .get(&canon_icon_id)
                            .map(|v| (canon_icon_id.as_str(), v))
                    });
                let drawn_img = if let Some((ik, (iw, ih, rgba))) = icon_entry {
                    ui.image(ik, *iw, *ih, rgba, content_x + 10.0, y + 9.0, 44.0, 44.0)
                } else {
                    false
                };
                if !drawn_img {
                    ui.rounded(
                        content_x + 10.0,
                        y + 9.0,
                        44.0,
                        44.0,
                        12.0,
                        if item.enabled {
                            my3_accent_soft()
                        } else {
                            nex_secondary()
                        },
                    );
                    ui.icon(
                        kind_icon,
                        content_x + 21.0,
                        y + 20.0,
                        22.0,
                        if item.enabled {
                            nex_primary()
                        } else {
                            my3_muted()
                        },
                    );
                }

                // Status badge pill ("ACTIVE" vs "OFF")
                let status_str = if item.enabled { "ACTIVE" } else { "OFF" };
                let status_w = if item.enabled { 48.0 } else { 34.0 };
                let text_x = content_x + 64.0;
                let max_title_w = (content_w - 280.0 - status_w).max(60.0);
                let fitted_title = ui.fit_text(Face::SemiBold, 14.5, &item.title, max_title_w);
                let title_w = ui.text(
                    Face::SemiBold,
                    14.5,
                    text_x,
                    y + 9.0,
                    my3_text(),
                    &fitted_title,
                );
                let badge_x = text_x + title_w + 8.0;
                ui.rounded(
                    badge_x,
                    y + 11.0,
                    status_w,
                    18.0,
                    9.0,
                    if item.enabled {
                        my3_accent_soft()
                    } else {
                        nex_secondary()
                    },
                );
                ui.centered_fit(
                    Face::SemiBold,
                    11.0,
                    [badge_x, y + 10.0, status_w + 6.0, 20.0],
                    if item.enabled {
                        nex_primary()
                    } else {
                        my3_muted()
                    },
                    status_str,
                );

                ui.text_clipped(
                    Face::Regular,
                    11.5,
                    text_x,
                    y + 34.0,
                    (content_w - 270.0).max(70.0),
                    my3_muted(),
                    &item.subtitle,
                );

                // Enable/Disable M3 switch + Export & Delete buttons
                let switch_t = self.anim.step_switch(&format!("local_{}", item.file), item.enabled, 0.016);
                ui.m3_switch_animated(toggle_r[0] + 2.0, y + 17.0, switch_t);
                if let Some(c) = ui.clip_rect(toggle_r) {
                    self.targets.push((c, Action::ToggleLocal(orig_idx)));
                }
                button(
                    ui,
                    &mut self.targets,
                    export_r,
                    "Export",
                    Action::ExportLocal(orig_idx),
                    false,
                );
                button(
                    ui,
                    &mut self.targets,
                    delete_r,
                    "Delete",
                    Action::DeleteLocal(orig_idx),
                    false,
                );
            }
            ui.set_clip(None);
            return;
        }

        // ---- Sub-View 2: Integrated Mini File Manager (`InstalledSubTab::FileManager`) ----
        // Row 1: Back, Forward, Up + Clickable Breadcrumb Trail + Import & New Folder CTAs
        let nav_y = 92.0 + slide_y;
        let nav_h = 38.0;
        let nav_btn_w = 38.0;
        let has_back = !self.catalog.fm_back_stack.is_empty();
        let has_fwd = !self.catalog.fm_forward_stack.is_empty();
        let has_up = !self.catalog.fm_current_dir.is_empty();
        button(
            ui,
            &mut self.targets,
            [content_x, nav_y, nav_btn_w, nav_h],
            "←",
            Action::FmBack,
            has_back,
        );
        button(
            ui,
            &mut self.targets,
            [content_x + 42.0, nav_y, nav_btn_w, nav_h],
            "→",
            Action::FmForward,
            has_fwd,
        );
        button(
            ui,
            &mut self.targets,
            [content_x + 84.0, nav_y, nav_btn_w, nav_h],
            "↑",
            Action::FmUp,
            has_up,
        );

        let right_cta_w = if compact { 256.0 } else { 296.0 };
        let imp_btn_w = (right_cta_w - 8.0) * 0.26;
        let imp_fld_w = (right_cta_w - 8.0) * 0.46;
        let new_folder_w = right_cta_w - 8.0 - imp_btn_w - imp_fld_w;
        let btn1_x = content_x + content_w - right_cta_w;
        let btn2_x = btn1_x + imp_btn_w + 4.0;
        let btn3_x = btn2_x + imp_fld_w + 4.0;
        button(
            ui,
            &mut self.targets,
            [btn1_x, nav_y, imp_btn_w, nav_h],
            "Import",
            Action::FmImportHere,
            false,
        );
        button(
            ui,
            &mut self.targets,
            [btn2_x, nav_y, imp_fld_w, nav_h],
            "Import Folder",
            Action::FmImportFolderHere,
            true,
        );
        button(
            ui,
            &mut self.targets,
            [btn3_x, nav_y, new_folder_w, nav_h],
            "+ Folder",
            Action::FmOpenNewFolder,
            false,
        );

        // Clickable Breadcrumb Bar between Up button and Right CTAs
        let bc_x = content_x + 128.0;
        let bc_w = (content_x + content_w - right_cta_w - 8.0 - bc_x).max(60.0);
        ui.rounded(bc_x, nav_y, bc_w, nav_h, 8.0, nex_secondary());
        ui.stroke_rounded(bc_x, nav_y, bc_w, nav_h, 8.0, 2.0, my3_border());
        let mut cur_bx = bc_x + 6.0;
        let root_lbl = format!("P{}", self.catalog.config.profile + 1);
        let root_bw = (ui.measure(Face::SemiBold, 12.0, &root_lbl) + 14.0).min(bc_w - 10.0);
        let root_br = [cur_bx, nav_y + 5.0, root_bw, nav_h - 10.0];
        ui.rounded(
            root_br[0],
            root_br[1],
            root_br[2],
            root_br[3],
            6.0,
            if self.catalog.fm_current_dir.is_empty() {
                my3_accent_soft()
            } else {
                nex_secondary()
            },
        );
        ui.centered_fit(Face::SemiBold, 11.8, root_br, nex_primary(), &root_lbl);
        self.targets.push((root_br, Action::FmBreadcrumb(0)));
        cur_bx += root_bw + 4.0;

        if !self.catalog.fm_current_dir.is_empty() {
            let parts: Vec<&str> = self
                .catalog
                .fm_current_dir
                .split('/')
                .filter(|s| !s.is_empty())
                .collect();
            for (idx, seg) in parts.iter().enumerate() {
                if cur_bx + 28.0 > bc_x + bc_w {
                    break;
                }
                ui.text(Face::Regular, 12.0, cur_bx, nav_y + 10.0, my3_muted(), "/");
                cur_bx += 9.0;
                let avail = (bc_x + bc_w - 6.0 - cur_bx).max(24.0);
                let fit_seg = ui.fit_text(Face::Medium, 11.8, seg, (avail - 12.0).max(16.0));
                let seg_w = (ui.measure(Face::Medium, 11.8, &fit_seg) + 12.0).min(avail);
                let seg_r = [cur_bx, nav_y + 5.0, seg_w, nav_h - 10.0];
                let is_last = idx + 1 == parts.len();
                ui.rounded(
                    seg_r[0],
                    seg_r[1],
                    seg_r[2],
                    seg_r[3],
                    6.0,
                    if is_last {
                        my3_accent_soft()
                    } else {
                        nex_secondary()
                    },
                );
                ui.centered_fit(
                    Face::Medium,
                    11.8,
                    seg_r,
                    if is_last { my3_text() } else { my3_muted() },
                    &fit_seg,
                );
                self.targets.push((seg_r, Action::FmBreadcrumb(idx + 1)));
                cur_bx += seg_w + 4.0;
            }
        }

        // Row 2: Quick Root Folder Pills (Root, Worlds, Mods, Packs, Shaders, Controls, Shots, Reports)
        let root_y = 136.0 + slide_y;
        let root_dirs = crate::document_store::FM_ROOT_DIRS;
        let r_gap = 4.0;
        let r_w = ((content_w - r_gap * (root_dirs.len() as f32 - 1.0)) / root_dirs.len() as f32)
            .max(38.0);
        for (i, (rel, label)) in root_dirs.iter().enumerate() {
            let rx = content_x + i as f32 * (r_w + r_gap);
            let active = self.catalog.fm_current_dir == *rel
                || (!rel.is_empty()
                    && self
                        .catalog
                        .fm_current_dir
                        .strip_prefix(*rel)
                        .is_some_and(|rest| rest.starts_with('/')));
            button(
                ui,
                &mut self.targets,
                [rx, root_y, r_w, 34.0],
                label,
                Action::FmNavigateRoot(rel),
                active,
            );
        }

        // Row 3: Multi-Select & Clipboard Action Toolbar
        let tool_y = 176.0 + slide_y;
        let sel_count = self.catalog.fm_selected.len();
        let clip_count = self
            .catalog
            .fm_clipboard
            .as_ref()
            .map_or(0, |(v, _)| v.len());
        let paste_label = if clip_count > 0 {
            format!("Paste ({clip_count})")
        } else {
            "Paste".into()
        };
        let del_label = if sel_count > 0 {
            format!("Delete ({sel_count})")
        } else {
            "Delete".into()
        };
        let has_dir_sel = self.catalog.fm_selected.iter().any(|rel| {
            self.catalog
                .fm_entries
                .iter()
                .any(|e| e.is_dir && &e.rel_path == rel)
        });
        let export_lbl = if has_dir_sel {
            "Export Folder".to_string()
        } else {
            "Export".to_string()
        };
        let tools: [(&str, Action, bool); 8] = [
            ("All", Action::FmSelectAll, false),
            ("Clear", Action::FmClearSelection, false),
            ("Copy", Action::FmCopy, sel_count > 0),
            ("Cut", Action::FmCut, sel_count > 0),
            (&paste_label, Action::FmPaste, clip_count > 0),
            ("Rename", Action::FmOpenRenameSelected, sel_count == 1),
            (&export_lbl, Action::FmExportSelected, sel_count > 0),
            (&del_label, Action::FmRequestDeleteSelected, sel_count > 0),
        ];
        let t_gap = 4.0;
        let t_w = ((content_w - t_gap * (tools.len() as f32 - 1.0)) / tools.len() as f32).max(38.0);
        for (i, (lbl, act, hi)) in tools.into_iter().enumerate() {
            let tx = content_x + i as f32 * (t_w + t_gap);
            button(ui, &mut self.targets, [tx, tool_y, t_w, 34.0], lbl, act, hi);
        }

        // Scrollable File & Directory Rows
        let top = 216.0 + slide_y;
        let bottom = h - 42.0;
        if self.catalog.fm_entries.is_empty() {
            self.list_view = None;
            let empty_h = (bottom - top - 8.0).clamp(96.0, 152.0);
            ui.rounded(content_x, top, content_w, empty_h, 10.0, nex_secondary());
            ui.stroke_rounded(content_x, top, content_w, empty_h, 10.0, 2.0, my3_border());
            ui.icon(
                Icon::Folder,
                content_x + 20.0,
                top + 20.0,
                24.0,
                nex_primary(),
            );
            ui.text(
                Face::SemiBold,
                15.0,
                content_x + 54.0,
                top + 18.0,
                my3_text(),
                "This folder is empty",
            );
            ui.hint_line(
                content_x + 54.0,
                top + 40.0,
                (content_w - 72.0).max(80.0),
                "Use Import to copy files from Android storage, + Folder to create a directory, or Paste from clipboard.",
                my3_muted(),
            );
            return;
        }

        let row_h = 64.0;
        let total_h = self.catalog.fm_entries.len() as f32 * row_h;
        let max_scroll = (total_h - (bottom - top)).max(0.0);
        self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
        self.list_view = Some([top, bottom, max_scroll]);

        ui.set_clip(Some([
            content_x - 2.0,
            top,
            content_w + 4.0,
            (bottom - top).max(1.0),
        ]));
        let entries_snapshot = self.catalog.fm_entries.clone();
        for (idx, entry) in entries_snapshot.iter().enumerate() {
            let y = top + idx as f32 * row_h - self.catalog.scroll;
            let card_h = 56.0;
            let selected = self.catalog.fm_selected.contains(&entry.rel_path);
            let check_r = [content_x + 4.0, y + 6.0, 44.0, 44.0];
            let actions_w = if compact { 256.0 } else { 304.0 };
            let open_r = [
                content_x + 48.0,
                y,
                (content_w - 52.0 - actions_w).max(60.0),
                card_h,
            ];
            let btn_w = (actions_w - 12.0) / 4.0;
            let exp_r = [content_x + content_w - actions_w, y + 6.0, btn_w, 44.0];
            let info_r = [exp_r[0] + btn_w + 4.0, y + 6.0, btn_w, 44.0];
            let ren_r = [info_r[0] + btn_w + 4.0, y + 6.0, btn_w, 44.0];
            let del_r = [ren_r[0] + btn_w + 4.0, y + 6.0, btn_w, 44.0];

            self.list_targets.push((open_r, Action::FmOpenEntry(idx)));
            self.list_targets
                .push((check_r, Action::FmToggleSelect(idx)));
            self.list_targets.push((exp_r, Action::FmExportSingle(idx)));
            self.list_targets.push((info_r, Action::FmOpenDetails(idx)));
            self.list_targets.push((ren_r, Action::FmOpenRename(idx)));
            self.list_targets
                .push((del_r, Action::FmRequestDeleteSingle(idx)));

            if y + card_h < top || y > bottom {
                continue;
            }
            ui.rounded(
                content_x,
                y,
                content_w,
                card_h,
                8.0,
                if selected {
                    my3_nav_active()
                } else {
                    nex_card()
                },
            );
            ui.stroke_rounded(
                content_x,
                y,
                content_w,
                card_h,
                8.0,
                2.0,
                if selected {
                    nex_primary()
                } else {
                    nex_border()
                },
            );

            ui.m3_checkbox(content_x + 14.0, y + 18.0, 20.0, selected, "");
            if let Some(c) = ui.clip_rect(check_r) {
                self.targets.push((c, Action::FmToggleSelect(idx)));
            }

            let (entry_icon, type_tag, tag_col) = if entry.is_dir {
                (Icon::Folder, "DIR", nex_primary())
            } else if entry.name.ends_with(".hmod")
                || entry.name.ends_with(".jar")
                || entry.name.ends_with(".mod.json")
            {
                (Icon::Mods, "MOD", nex_primary())
            } else if entry.name.ends_with(".hshader") {
                (Icon::Shaders, "SHD", mc_diamond_accent())
            } else if entry.name.ends_with(".zip") {
                (Icon::Packs, "ZIP", mc_diamond_accent())
            } else {
                (Icon::FileText, "FILE", my3_muted())
            };
            ui.rounded(
                content_x + 44.0,
                y + 10.0,
                36.0,
                36.0,
                7.0,
                if entry.is_dir {
                    my3_accent_soft()
                } else {
                    nex_secondary()
                },
            );
            ui.icon(
                entry_icon,
                content_x + 53.0,
                y + 19.0,
                18.0,
                tag_col,
            );

            let tx = content_x + 88.0;
            let badge_w = 40.0;
            let max_tw = (content_w - 96.0 - actions_w).max(50.0);
            let title_max = (max_tw - badge_w - 8.0).max(40.0);
            let fit_name = ui.fit_text(Face::SemiBold, 13.8, &entry.name, title_max);
            let name_w = ui.text(
                Face::SemiBold,
                13.8,
                tx,
                y + 7.0,
                my3_text(),
                &fit_name,
            );
            let bx = tx + name_w + 6.0;
            if bx + badge_w <= tx + max_tw {
                ui.rounded(bx, y + 8.0, badge_w, 18.0, 4.0, nex_secondary());
                ui.stroke_rounded(bx, y + 8.0, badge_w, 18.0, 4.0, 1.5, tag_col);
                ui.centered_fit(Face::SemiBold, 9.5, [bx, y + 8.0, badge_w, 18.0], tag_col, type_tag);
            }
            let meta_line = if entry.is_dir {
                format!("Folder  •  {} item(s)  •  Tap to open", entry.size_bytes)
            } else {
                format!(
                    "{}  •  {}  •  {}",
                    entry.kind_label,
                    crate::catalog::format_file_size(entry.size_bytes),
                    crate::document_store::format_timestamp_utc(entry.modified_secs)
                )
            };
            ui.text_clipped(
                Face::Regular,
                11.5,
                tx,
                y + 30.0,
                max_tw,
                my3_muted(),
                &meta_line,
            );
            if let Some(c) = ui.clip_rect(open_r) {
                self.targets.push((c, Action::FmOpenEntry(idx)));
            }

            button(
                ui,
                &mut self.targets,
                exp_r,
                "Export",
                Action::FmExportSingle(idx),
                false,
            );
            button(
                ui,
                &mut self.targets,
                info_r,
                "Details",
                Action::FmOpenDetails(idx),
                false,
            );
            button(
                ui,
                &mut self.targets,
                ren_r,
                "Rename",
                Action::FmOpenRename(idx),
                false,
            );
            button(
                ui,
                &mut self.targets,
                del_r,
                "Delete",
                Action::FmRequestDeleteSingle(idx),
                false,
            );
        }
        ui.set_clip(None);
    }

    /// Modal dialogs for the Integrated Mini File Manager:
    /// - Mandatory Delete Confirmation (`FmModal::ConfirmDelete`)
    /// - Rename with `Ui::text_field` & path-traversal validation (`FmModal::Rename`)
    /// - Create New Folder with `Ui::text_field` (`FmModal::NewFolder`)
    /// - View File Details with metadata & read-only text preview (`FmModal::Details`)
    fn draw_fm_modal(&mut self, ui: &mut Ui, w: f32, h: f32, ime_top_dp: Option<f32>) {
        let Some(modal) = self.catalog.fm_modal.clone() else {
            return;
        };
        self.targets.clear();
        self.list_targets.clear();
        self.list_view = None;

        let modal_t = self.anim.modal_anim.clamp(0.2, 1.0);
        ui.rounded(
            0.0,
            0.0,
            w,
            h,
            0.0,
            horizon_client::hud::rgba(6, 5, 12, (185.0 * modal_t) as u8),
        );

        match modal {
            crate::catalog::FmModal::ConfirmDelete { paths } => {
                let mw = (w - 32.0).min(436.0);
                let mh = 204.0;
                let mx = (w - mw) * 0.5;
                let my = (h - mh) * 0.5;
                ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
                ui.stroke_rounded(
                    mx,
                    my,
                    mw,
                    mh,
                    10.0,
                    2.0,
                    horizon_client::ui_theme::active_theme().danger,
                );
                ui.icon(
                    Icon::Trash,
                    mx + 20.0,
                    my + 20.0,
                    22.0,
                    horizon_client::ui_theme::active_theme().danger,
                );
                let title = if paths.len() == 1 {
                    "Delete selected item?".to_owned()
                } else {
                    format!("Delete {} selected items?", paths.len())
                };
                ui.text(
                    Face::SemiBold,
                    18.0,
                    mx + 50.0,
                    my + 18.0,
                    my3_text(),
                    &title,
                );
                let preview_names = paths.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                ui.text_clipped(
                    Face::Medium,
                    12.8,
                    mx + 20.0,
                    my + 54.0,
                    mw - 40.0,
                    nex_primary(),
                    &preview_names,
                );
                ui.hint_line(
                    mx + 20.0,
                    my + 82.0,
                    mw - 40.0,
                    "This permanently deletes the selected file(s) from this profile and cannot be undone.",
                    my3_muted(),
                );
                let bw = (mw - 52.0) * 0.5;
                button(
                    ui,
                    &mut self.targets,
                    [mx + 20.0, my + mh - 60.0, bw, 44.0],
                    "Cancel",
                    Action::FmCloseModal,
                    false,
                );
                button(
                    ui,
                    &mut self.targets,
                    [mx + 32.0 + bw, my + mh - 60.0, bw, 44.0],
                    "Confirm Delete",
                    Action::FmConfirmDelete,
                    true,
                );
            }
            crate::catalog::FmModal::Rename { target_rel } => {
                let mw = (w - 32.0).min(440.0);
                let mh = 208.0;
                let mx = (w - mw) * 0.5;
                let mut my = (h - mh) * 0.5;
                if let Some(ime_y) = ime_top_dp {
                    my = my.min((ime_y - mh - 8.0).max(6.0));
                }
                ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
                ui.stroke_rounded(mx, my, mw, mh, 10.0, 2.0, nex_primary());
                ui.text(
                    Face::SemiBold,
                    18.0,
                    mx + 20.0,
                    my + 16.0,
                    my3_text(),
                    "Rename File or Folder",
                );
                ui.hint_line(
                    mx + 20.0,
                    my + 44.0,
                    mw - 40.0,
                    &format!("Target: /{target_rel} (Slashes and '..' are rejected)"),
                    my3_muted(),
                );
                let field_r = ui.text_field(
                    mx + 20.0,
                    my + 72.0,
                    mw - 40.0,
                    50.0,
                    "NEW NAME",
                    &self.catalog.fm_input_text,
                    "Enter new filename",
                    self.catalog.editing == Some("fm_rename"),
                );
                self.targets.push((field_r, Action::Field("fm_rename")));
                let bw = (mw - 52.0) * 0.5;
                button(
                    ui,
                    &mut self.targets,
                    [mx + 20.0, my + mh - 60.0, bw, 44.0],
                    "Cancel",
                    Action::FmCloseModal,
                    false,
                );
                button(
                    ui,
                    &mut self.targets,
                    [mx + 32.0 + bw, my + mh - 60.0, bw, 44.0],
                    "Save Name",
                    Action::FmSubmitRename,
                    true,
                );
            }
            crate::catalog::FmModal::NewFolder => {
                let mw = (w - 32.0).min(440.0);
                let mh = 208.0;
                let mx = (w - mw) * 0.5;
                let mut my = (h - mh) * 0.5;
                if let Some(ime_y) = ime_top_dp {
                    my = my.min((ime_y - mh - 8.0).max(6.0));
                }
                ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
                ui.stroke_rounded(mx, my, mw, mh, 10.0, 2.0, nex_primary());
                ui.text(
                    Face::SemiBold,
                    18.0,
                    mx + 20.0,
                    my + 16.0,
                    my3_text(),
                    "Create New Folder",
                );
                let loc = if self.catalog.fm_current_dir.is_empty() {
                    "/".to_owned()
                } else {
                    format!("/{}", self.catalog.fm_current_dir)
                };
                ui.hint_line(
                    mx + 20.0,
                    my + 44.0,
                    mw - 40.0,
                    &format!("Location: {loc}"),
                    my3_muted(),
                );
                let field_r = ui.text_field(
                    mx + 20.0,
                    my + 72.0,
                    mw - 40.0,
                    50.0,
                    "FOLDER NAME",
                    &self.catalog.fm_input_text,
                    "Enter folder name",
                    self.catalog.editing == Some("fm_new_folder"),
                );
                self.targets.push((field_r, Action::Field("fm_new_folder")));
                let bw = (mw - 52.0) * 0.5;
                button(
                    ui,
                    &mut self.targets,
                    [mx + 20.0, my + mh - 60.0, bw, 44.0],
                    "Cancel",
                    Action::FmCloseModal,
                    false,
                );
                button(
                    ui,
                    &mut self.targets,
                    [mx + 32.0 + bw, my + mh - 60.0, bw, 44.0],
                    "Create Folder",
                    Action::FmSubmitNewFolder,
                    true,
                );
            }
            crate::catalog::FmModal::Details(details) => {
                let mw = (w - 32.0).min(580.0);
                let mh = (h - 28.0).min(368.0);
                let mx = (w - mw) * 0.5;
                let my = (h - mh) * 0.5;
                ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
                ui.stroke_rounded(mx, my, mw, mh, 10.0, 2.0, nex_primary());
                ui.text_clipped(
                    Face::SemiBold,
                    17.5,
                    mx + 20.0,
                    my + 16.0,
                    mw - 86.0,
                    my3_text(),
                    &details.name,
                );
                let close_r = [mx + mw - 58.0, my + 12.0, 44.0, 44.0];
                icon_action_button(
                    ui,
                    &mut self.targets,
                    close_r,
                    nex_secondary(),
                    Icon::Close,
                    Action::FmCloseModal,
                );

                let meta_summary = format!(
                    "Path: /{}  •  Kind: {}  •  Size: {} ({} bytes)  •  Modified: {}",
                    details.rel_path,
                    details.kind_label,
                    crate::catalog::format_file_size(details.size_bytes),
                    details.size_bytes,
                    details.modified_label
                );
                ui.hint_line(mx + 20.0, my + 44.0, mw - 84.0, &meta_summary, mc_diamond_accent());
                ui.fill(mx + 18.0, my + 68.0, mw - 36.0, 2.0, my3_border());

                let box_y = my + 78.0;
                let box_h = (mh - 144.0).max(60.0);
                ui.rounded(mx + 18.0, box_y, mw - 36.0, box_h, 8.0, nex_card());
                ui.stroke_rounded(mx + 18.0, box_y, mw - 36.0, box_h, 8.0, 2.0, nex_border());
                ui.set_clip(Some([mx + 22.0, box_y + 4.0, mw - 44.0, box_h - 8.0]));
                for (i, line) in details.preview_lines.iter().enumerate() {
                    let ly = box_y + 8.0 + i as f32 * 18.0;
                    if ly + 16.0 > box_y + box_h {
                        break;
                    }
                    ui.text_clipped(Face::Mono, 11.8, mx + 26.0, ly, mw - 52.0, my3_text(), line);
                }
                ui.set_clip(None);

                let btn_y = my + mh - 56.0;
                if let Some(entry_idx) = self
                    .catalog
                    .fm_entries
                    .iter()
                    .position(|e| e.rel_path == details.rel_path)
                {
                    let bw = (mw - 56.0) / 4.0;
                    button(
                        ui,
                        &mut self.targets,
                        [mx + 18.0, btn_y, bw, 44.0],
                        "Rename",
                        Action::FmOpenRename(entry_idx),
                        false,
                    );
                    button(
                        ui,
                        &mut self.targets,
                        [mx + 24.0 + bw, btn_y, bw, 44.0],
                        "Export",
                        Action::FmExportSingle(entry_idx),
                        false,
                    );
                    button(
                        ui,
                        &mut self.targets,
                        [mx + 30.0 + bw * 2.0, btn_y, bw, 44.0],
                        "Delete",
                        Action::FmRequestDeleteSingle(entry_idx),
                        false,
                    );
                    button(
                        ui,
                        &mut self.targets,
                        [mx + 36.0 + bw * 3.0, btn_y, bw, 44.0],
                        "Done",
                        Action::FmCloseModal,
                        true,
                    );
                } else {
                    button(
                        ui,
                        &mut self.targets,
                        [mx + mw - 134.0, btn_y, 116.0, 44.0],
                        "Close",
                        Action::FmCloseModal,
                        true,
                    );
                }
            }
        }
    }

    /// Full screen Material 3 view for update detection and automated installation.
    fn draw_update_fullscreen_ui(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let status = crate::updater::get_status();
        let (info, is_downloading, is_downloaded) = match &status {
            crate::updater::UpdateStatus::Available(info) => (Some(info.clone()), false, false),
            crate::updater::UpdateStatus::Downloading { .. } => {
                let info = self.catalog.update_info.clone();
                (info, true, false)
            }
            crate::updater::UpdateStatus::Downloaded { .. } => {
                let info = self.catalog.update_info.clone();
                (info, false, true)
            }
            crate::updater::UpdateStatus::Error(_) => {
                let info = self.catalog.update_info.clone();
                (info, false, false)
            }
            _ => (None, false, false),
        };

        if let Some(ref i) = info {
            self.catalog.update_info = Some(i.clone());
            if !self.catalog.update_ui_open && status != crate::updater::UpdateStatus::Dismissed {
                self.catalog.update_ui_open = true;
            }
        }

        if !self.catalog.update_ui_open {
            return;
        }

        let Some(info) = self.catalog.update_info.clone() else {
            return;
        };

        // Material 3 Animation: smooth slide-up and fade-in
        self.catalog.update_anim_time = (self.catalog.update_anim_time + 0.06).min(1.0);
        let ease = 1.0 - (1.0 - self.catalog.update_anim_time).powi(3);
        let slide_y = (1.0 - ease) * 60.0;

        self.targets.clear();
        self.list_targets.clear();
        self.list_view = None;

        // Full screen background scrim
        ui.rounded(
            0.0,
            0.0,
            w,
            h,
            0.0,
            horizon_client::hud::rgba(8, 7, 16, (235.0 * ease) as u8),
        );

        // Center Material 3 Container Card
        let mw = (w - 32.0).clamp(320.0, 680.0);
        let mh = (h - 28.0).clamp(340.0, 520.0);
        let mx = (w - mw) * 0.5;
        let my = (h - mh) * 0.5 + slide_y;

        ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
        ui.stroke_rounded(mx, my, mw, mh, 10.0, 2.0, nex_primary());

        // Header with Obsidian & Emerald/Diamond Icon Badge
        let head_y = my + 18.0;
        let icon_box_r = [mx + 20.0, head_y, 46.0, 46.0];
        ui.rounded(
            icon_box_r[0],
            icon_box_r[1],
            icon_box_r[2],
            icon_box_r[3],
            8.0,
            my3_accent_soft(),
        );
        ui.stroke_rounded(
            icon_box_r[0],
            icon_box_r[1],
            icon_box_r[2],
            icon_box_r[3],
            8.0,
            2.0,
            nex_primary(),
        );
        ui.icon(
            Icon::HorizonLogo,
            mx + 32.0,
            head_y + 12.0,
            22.0,
            nex_primary(),
        );

        let title_x = mx + 76.0;
        ui.text(
            Face::SemiBold,
            19.0,
            title_x,
            head_y + 1.0,
            my3_text(),
            "Nex Launcher Update",
        );
        let badge_text = format!("v{}  →  v{}", crate::updater::CURRENT_VERSION, info.version);
        let badge_w = ui.measure(Face::SemiBold, 11.8, &badge_text) + 18.0;
        let badge_r = [title_x, head_y + 25.0, badge_w, 22.0];
        ui.rounded(
            badge_r[0],
            badge_r[1],
            badge_r[2],
            badge_r[3],
            6.0,
            mc_diamond_soft(),
        );
        ui.stroke_rounded(
            badge_r[0],
            badge_r[1],
            badge_r[2],
            badge_r[3],
            6.0,
            2.0,
            mc_diamond_accent(),
        );
        ui.centered_fit(Face::SemiBold, 11.5, badge_r, mc_diamond_accent(), &badge_text);

        // Changelog Content Box
        let box_y = head_y + 56.0;
        let box_h = (mh - 168.0).max(110.0);
        let box_w = mw - 40.0;
        ui.rounded(mx + 20.0, box_y, box_w, box_h, 8.0, nex_card());
        ui.stroke_rounded(mx + 20.0, box_y, box_w, box_h, 8.0, 2.0, my3_border());

        ui.text(
            Face::SemiBold,
            13.5,
            mx + 32.0,
            box_y + 12.0,
            nex_primary(),
            "What's New in this release:",
        );

        let lines: Vec<&str> = info.changelog.lines().collect();
        let line_h = 20.0;
        let text_top = box_y + 36.0;
        let text_bottom = box_y + box_h - 10.0;
        let mut cur_ty = text_top;
        ui.set_clip(Some([
            mx + 28.0,
            text_top,
            box_w - 16.0,
            (text_bottom - text_top).max(1.0),
        ]));
        for line in lines {
            if cur_ty + line_h > text_bottom {
                break;
            }
            let is_header = line.starts_with('#');
            let is_bullet = line.starts_with('-') || line.starts_with('*');
            let (draw_text, face, size, col) = if is_header {
                (
                    line.trim_start_matches('#').trim(),
                    Face::SemiBold,
                    13.5,
                    my3_text(),
                )
            } else if is_bullet {
                (line, Face::Regular, 12.5, my3_text())
            } else {
                (line, Face::Regular, 12.0, my3_muted())
            };
            ui.text_clipped(face, size, mx + 32.0, cur_ty, box_w - 24.0, col, draw_text);
            cur_ty += line_h;
        }
        ui.set_clip(None);

        // Progress or Status Bar when downloading / installing (emerald/diamond 2px framed bar)
        let status_y = my + mh - 80.0;
        match &status {
            crate::updater::UpdateStatus::Downloading {
                progress,
                downloaded,
                total,
            } => {
                let track_w = mw - 40.0;
                let track_r = [mx + 20.0, status_y, track_w, 12.0];
                ui.rounded(
                    track_r[0],
                    track_r[1],
                    track_r[2],
                    track_r[3],
                    5.0,
                    nex_card(),
                );
                ui.stroke_rounded(
                    track_r[0],
                    track_r[1],
                    track_r[2],
                    track_r[3],
                    5.0,
                    2.0,
                    my3_border(),
                );
                let fill_w = (track_w * progress).clamp(6.0, track_w);
                ui.rounded(
                    track_r[0],
                    track_r[1],
                    fill_w,
                    track_r[3],
                    5.0,
                    nex_primary(),
                );
                let prog_lbl = format!(
                    "Downloading: {:.1} / {:.1} MiB ({:.0}%)",
                    *downloaded as f32 / 1048576.0,
                    *total as f32 / 1048576.0,
                    progress * 100.0
                );
                ui.text(
                    Face::SemiBold,
                    12.0,
                    mx + 20.0,
                    status_y - 19.0,
                    mc_diamond_accent(),
                    &prog_lbl,
                );
            }
            crate::updater::UpdateStatus::Downloaded { .. } => {
                ui.text(
                    Face::SemiBold,
                    12.2,
                    mx + 20.0,
                    status_y - 16.0,
                    nex_primary(),
                    "Download complete. Ready to install.",
                );
            }
            crate::updater::UpdateStatus::Error(e) => {
                ui.text_clipped(
                    Face::Medium,
                    12.0,
                    mx + 20.0,
                    status_y - 16.0,
                    (mw - 40.0).max(80.0),
                    horizon_client::ui_theme::active_theme().danger,
                    e,
                );
            }
            _ => {}
        }

        // Bottom CTA Buttons (>=44dp)
        let btn_y = my + mh - 56.0;
        let btn_h = 44.0;
        let dismiss_w = 112.0;
        let update_btn_w = 196.0;

        button(
            ui,
            &mut self.targets,
            [mx + 20.0, btn_y, dismiss_w, btn_h],
            "Later",
            Action::CloseUpdateScreen,
            false,
        );

        let (btn_lbl, btn_act, btn_enabled) = if is_downloading {
            ("Downloading...", Action::TriggerUpdateInstall, false)
        } else if is_downloaded {
            ("Install Now", Action::TriggerUpdateInstall, true)
        } else {
            ("Update & Install", Action::TriggerUpdateInstall, true)
        };

        button(
            ui,
            &mut self.targets,
            [mx + mw - 20.0 - update_btn_w, btn_y, update_btn_w, btn_h],
            btn_lbl,
            btn_act,
            btn_enabled,
        );
    }

    /// Material You 3 Project Detail Dialog showing Modrinth PFP, Description,
    /// Gallery Screenshots, and selectable Versions to Download.
    fn draw_project_modal(&mut self, ui: &mut Ui, w: f32, h: f32) {
        // The install label asks the catalog about the project the modal is showing, so work it out
        // before the modal is borrowed mutably for drawing.
        let Some(install_label) = self.catalog.project_modal.as_ref().map(|modal| {
            let version = modal
                .versions
                .get(modal.selected_version)
                .map_or_else(|| "Latest".to_owned(), |v| v.number.clone());
            if let Some(bundled) = modal.bundled_id {
                if self.catalog.bundled_enabled.contains(bundled) {
                    "Installed (Tap to Disable)".to_owned()
                } else {
                    format!("Enable Built-in ({version})")
                }
            } else if let Some(state) = self.catalog.download_label(&modal.project) {
                state
            } else {
                format!("Download {} ({version})", modal.project.kind.label())
            }
        }) else {
            return;
        };
        let Some(modal) = &mut self.catalog.project_modal else {
            return;
        };
        self.targets.clear();
        self.list_targets.clear();

        // Scrim backdrop
        let alpha = (185.0 * self.anim.modal_anim.clamp(0.2, 1.0)) as u8;
        ui.rounded(
            0.0,
            0.0,
            w,
            h,
            0.0,
            horizon_client::hud::rgba(6, 5, 12, alpha),
        );

        let scale_in = 0.94 + 0.06 * self.anim.modal_anim.clamp(0.0, 1.0);
        let mw = ((w - 44.0).min(640.0) * scale_in).max(280.0);
        let mh = ((h - 36.0).min(385.0) * scale_in).max(230.0);
        let mx = (w - mw) * 0.5;
        let my = (h - mh) * 0.5;

        ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
        ui.stroke_rounded(mx, my, mw, mh, 10.0, 2.0, nex_primary());

        // Modal Top Header (PFP + Title + Author/Downloads + >=44dp Close Button)
        let icon_drawn = if let Some((iw, ih, rgba)) = self.catalog.icons.get(&modal.project.id) {
            ui.image(
                &modal.project.id,
                *iw,
                *ih,
                rgba,
                mx + 18.0,
                my + 14.0,
                52.0,
                52.0,
            )
        } else {
            false
        };
        if !icon_drawn {
            ui.rounded(mx + 18.0, my + 14.0, 52.0, 52.0, 8.0, my3_accent_soft());
            ui.stroke_rounded(mx + 18.0, my + 14.0, 52.0, 52.0, 8.0, 2.0, nex_primary());
            ui.icon(
                page_icon(self.catalog.page),
                mx + 32.0,
                my + 28.0,
                24.0,
                nex_primary(),
            );
        }

        let close_rect = [mx + mw - 60.0, my + 14.0, 44.0, 44.0];
        icon_action_button(
            ui,
            &mut self.targets,
            close_rect,
            nex_secondary(),
            Icon::Close,
            Action::CloseProjectModal,
        );

        let title_max = (mw - 156.0).max(100.0);
        let fitted_title = ui.fit_text(Face::SemiBold, 19.0, &modal.project.title, title_max);
        ui.text(
            Face::SemiBold,
            19.0,
            mx + 80.0,
            my + 14.0,
            my3_text(),
            &fitted_title,
        );

        let mut meta_parts = vec![format!("by {}", modal.author)];
        if modal.downloads > 0 {
            meta_parts.push(format!("{} downloads", format_downloads(modal.downloads)));
        }
        if !modal.license.is_empty() {
            meta_parts.push(modal.license.clone());
        }
        if modal.loading {
            meta_parts.push("Syncing Modrinth details...".into());
        }
        let meta_line = meta_parts.join("  •  ");
        let fitted_meta = ui.fit_text(Face::Medium, 12.2, &meta_line, title_max);
        ui.text(
            Face::Medium,
            12.2,
            mx + 80.0,
            my + 41.0,
            mc_diamond_accent(),
            &fitted_meta,
        );

        // Crisp 2px divider under modal header
        ui.fill(mx + 16.0, my + 74.0, mw - 32.0, 2.0, my3_border());

        // Scrollable Body Area (Description + Gallery Screenshots + Versions List)
        let body_top = my + 84.0;
        let body_bottom = my + mh - 68.0;
        let inner_x = mx + 18.0;
        let inner_w = mw - 36.0;

        let desc_lines =
            wrap_text_lines(ui, Face::Regular, 13.2, &modal.description, inner_w - 8.0);
        let desc_h = (desc_lines.len() as f32 * 19.5).max(24.0);
        let gallery_h = if modal.screenshots.is_empty() {
            0.0
        } else {
            120.0
        };
        let versions_h = 30.0 + (modal.versions.len().min(6) as f32) * 48.0;
        let total_content_h = 24.0 + desc_h + gallery_h + versions_h + 16.0;
        let max_scroll = (total_content_h - (body_bottom - body_top)).max(0.0);
        modal.scroll = modal.scroll.clamp(0.0, max_scroll);
        self.list_view = Some([body_top, body_bottom, max_scroll]);

        ui.set_clip(Some([
            mx + 4.0,
            body_top,
            mw - 8.0,
            (body_bottom - body_top).max(1.0),
        ]));
        let mut cy = body_top - modal.scroll;

        // Section 1: About / Description
        if cy + 20.0 >= body_top && cy <= body_bottom {
            ui.text(
                Face::SemiBold,
                14.0,
                inner_x,
                cy,
                nex_primary(),
                "About Project",
            );
        }
        cy += 22.0;
        for line in &desc_lines {
            if cy + 19.0 >= body_top && cy <= body_bottom {
                ui.text(Face::Regular, 13.2, inner_x, cy, my3_text(), line);
            }
            cy += 19.5;
        }
        cy += 8.0;

        // Section 2: Screenshots (from Modrinth gallery)
        if !modal.screenshots.is_empty() {
            if cy + 20.0 >= body_top && cy <= body_bottom {
                ui.text(
                    Face::SemiBold,
                    14.5,
                    inner_x,
                    cy,
                    nex_primary(),
                    "Screenshots",
                );
            }
            cy += 24.0;
            let count = modal.screenshots.len().min(3) as f32;
            let gap = 10.0;
            let card_w = ((inner_w - gap * (count - 1.0)) / count).clamp(110.0, 200.0);
            let card_h = 86.0;
            if cy + card_h >= body_top && cy <= body_bottom {
                for (idx, (caption, sw, sh, rgba)) in modal.screenshots.iter().take(3).enumerate() {
                    let sx = inner_x + idx as f32 * (card_w + gap);
                    ui.rounded(sx, cy, card_w, card_h, 8.0, nex_card());
                    ui.stroke_rounded(sx, cy, card_w, card_h, 8.0, 2.0, nex_border());
                    let key = format!("shot:{}:{idx}", modal.project.id);
                    let _ = ui.image(
                        &key,
                        *sw,
                        *sh,
                        rgba,
                        sx + 3.0,
                        cy + 3.0,
                        card_w - 6.0,
                        card_h - 24.0,
                    );
                    let cap_fit = ui.fit_text(Face::Regular, 11.5, caption, card_w - 12.0);
                    ui.text(
                        Face::Regular,
                        11.5,
                        sx + 6.0,
                        cy + card_h - 18.0,
                        my3_muted(),
                        &cap_fit,
                    );
                }
            }
            cy += card_h + 12.0;
        }

        // Section 3: Selectable Versions to Download (>=44dp rows, crisp 2px border)
        if cy + 20.0 >= body_top && cy <= body_bottom {
            ui.text(
                Face::SemiBold,
                14.5,
                inner_x,
                cy,
                nex_primary(),
                "Available Versions",
            );
        }
        cy += 24.0;
        for (v_idx, ver) in modal.versions.iter().take(6).enumerate() {
            let selected = modal.selected_version == v_idx;
            let row_rect = [inner_x, cy, inner_w, 44.0];
            self.list_targets
                .push((row_rect, Action::SelectModalVersion(v_idx)));
            if cy + 44.0 >= body_top && cy <= body_bottom {
                ui.rounded(
                    inner_x,
                    cy,
                    inner_w,
                    44.0,
                    8.0,
                    if selected {
                        my3_accent_soft()
                    } else {
                        nex_card()
                    },
                );
                ui.stroke_rounded(
                    inner_x,
                    cy,
                    inner_w,
                    44.0,
                    8.0,
                    2.0,
                    if selected {
                        nex_primary()
                    } else {
                        nex_border()
                    },
                );
                let ver_title = format!(
                    "{}v{}  •  MC {}  ({})",
                    if selected { "● " } else { "○ " },
                    ver.number,
                    ver.game_versions.first().map_or("26.3", String::as_str),
                    if ver.loaders.is_empty() {
                        modal.project.source.label().to_owned()
                    } else {
                        ver.loaders.join(", ")
                    }
                );
                let fitted_v = ui.fit_text(Face::Medium, 13.5, &ver_title, inner_w - 24.0);
                ui.text(
                    Face::Medium,
                    13.5,
                    inner_x + 14.0,
                    cy + 12.0,
                    if selected { my3_text() } else { my3_muted() },
                    &fitted_v,
                );
                if let Some(c) = ui.clip_rect(row_rect) {
                    self.targets.push((c, Action::SelectModalVersion(v_idx)));
                }
            }
            cy += 48.0;
        }

        ui.set_clip(None);
        // Modal Bottom Action Bar (>=44dp Close & Install buttons)
        ui.fill(mx + 16.0, my + mh - 62.0, mw - 32.0, 2.0, my3_border());

        button(
            ui,
            &mut self.targets,
            [mx + 18.0, my + mh - 54.0, 114.0, 44.0],
            "Close",
            Action::CloseProjectModal,
            false,
        );
        button(
            ui,
            &mut self.targets,
            [mx + 142.0, my + mh - 54.0, mw - 160.0, 44.0],
            &install_label,
            Action::InstallModalProject,
            true,
        );
    }

    fn draw_diagnostics_summary_modal(&mut self, ui: &mut Ui, w: f32, h: f32) {
        self.targets.clear();
        self.list_targets.clear();
        self.list_view = None;

        let modal_t = self.anim.modal_anim.clamp(0.25, 1.0);
        ui.rounded(
            0.0,
            0.0,
            w,
            h,
            0.0,
            horizon_client::hud::rgba(4, 6, 14, (198.0 * modal_t) as u8),
        );

        let mw = (w - 28.0).clamp(320.0, 560.0);
        let mh = (h - 24.0).clamp(248.0, 356.0);
        let mx = (w - mw) * 0.5;
        let my = (h - mh) * 0.5 + (1.0 - modal_t) * 10.0;

        ui.rounded(
            mx + 2.0,
            my + 6.0,
            mw,
            mh,
            22.0,
            horizon_client::hud::rgba(0, 0, 0, 175),
        );
        ui.rounded(mx, my, mw, mh, 10.0, nex_secondary());
        ui.stroke_rounded(mx, my, mw, mh, 10.0, 2.0, nex_primary());

        // Header icon & title
        ui.rounded(mx + 18.0, my + 14.0, 38.0, 38.0, 8.0, my3_accent_soft());
        ui.stroke_rounded(mx + 18.0, my + 14.0, 38.0, 38.0, 8.0, 2.0, nex_primary());
        ui.icon(Icon::Terminal, mx + 28.0, my + 24.0, 18.0, nex_primary());
        ui.text(
            Face::SemiBold,
            17.5,
            mx + 66.0,
            my + 13.0,
            my3_text(),
            "Diagnostics & Runtime Health Summary",
        );
        ui.text(
            Face::Regular,
            12.0,
            mx + 66.0,
            my + 34.0,
            my3_muted(),
            "Live renderer pipeline, profile state, error log & telemetry status",
        );

        ui.fill(mx + 16.0, my + 60.0, mw - 32.0, 2.0, my3_border());

        // 2x2 Metric Grid Cards
        let c = &self.catalog.config;
        let gx = mx + 18.0;
        let gw = mw - 36.0;
        let half_w = (gw - 10.0) * 0.5;
        let card1_y = my + 70.0;
        let card2_y = card1_y + 54.0;

        let gpu_txt = format!(
            "{}  •  {}% Scale  •  {}",
            c.renderer.label(),
            c.render_scale.percent(),
            c.device.display_label()
        );
        let prof_txt = format!(
            "Profile {}  •  UI {}  •  {}",
            c.profile + 1,
            c.ui_scale_label(),
            c.input_host.label()
        );
        let anim_txt = format!(
            "Launcher Anim: {}  •  Game Anim: {}",
            if c.disable_launcher_animations {
                "OFF"
            } else {
                "ON"
            },
            if c.disable_game_animations {
                "OFF"
            } else {
                "ON"
            }
        );
        let perf_txt = format!(
            "SuperPerf: {}  •  FastUpload: {}  •  ADPF: {}",
            if c.super_perf_mode { "ON" } else { "OFF" },
            if c.fast_chunk_upload { "ON" } else { "OFF" },
            if c.device.performance_hints {
                "ON"
            } else {
                "OFF"
            }
        );

        for (r_idx, (title, val, x_off, y_pos)) in [
            ("GRAPHICS & DISPLAY PIPELINE", gpu_txt.as_str(), gx, card1_y),
            (
                "ACTIVE PROFILE & INPUT HOST",
                prof_txt.as_str(),
                gx + half_w + 10.0,
                card1_y,
            ),
            ("ANIMATION & MOTION STATE", anim_txt.as_str(), gx, card2_y),
            (
                "PERFORMANCE & UPLOAD BOOST",
                perf_txt.as_str(),
                gx + half_w + 10.0,
                card2_y,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let _ = r_idx;
            ui.rounded(x_off, y_pos, half_w, 48.0, 8.0, nex_card());
            ui.stroke_rounded(x_off, y_pos, half_w, 48.0, 8.0, 2.0, nex_border());
            ui.text_clipped(
                Face::SemiBold,
                10.8,
                x_off + 10.0,
                y_pos + 6.0,
                half_w - 20.0,
                mc_diamond_accent(),
                title,
            );
            let fit_v = ui.fit_text(Face::Medium, 12.0, val, half_w - 20.0);
            ui.text(
                Face::Medium,
                12.0,
                x_off + 10.0,
                y_pos + 24.0,
                my3_text(),
                &fit_v,
            );
        }

        // Summary & Error Log Box
        let log_y = card2_y + 56.0;
        let log_h = (mh - (log_y - my) - 66.0).max(58.0);
        ui.rounded(gx, log_y, gw, log_h, 8.0, nex_card());
        ui.stroke_rounded(gx, log_y, gw, log_h, 8.0, 2.0, nex_border());

        let summary_str = crate::diagnostics::summary(&self.home);
        let err_str = std::fs::read_to_string(self.home.join("android-error.txt"))
            .ok()
            .map(|e| crate::diagnostics::redact(&e))
            .unwrap_or_else(|| {
                "None — last session exited cleanly with zero unhandled errors.".into()
            });

        ui.text(
            Face::SemiBold,
            11.2,
            gx + 12.0,
            log_y + 6.0,
            nex_primary(),
            "DIAGNOSTICS SUMMARY & LAST HANDLED ERROR",
        );
        let fit_sum = ui.fit_text(Face::Regular, 11.8, &summary_str, gw - 24.0);
        ui.text(
            Face::Regular,
            11.8,
            gx + 12.0,
            log_y + 24.0,
            my3_text(),
            &fit_sum,
        );
        let fit_err = ui.fit_text(
            Face::Mono,
            11.5,
            &format!("Last Error: {err_str}"),
            gw - 24.0,
        );
        ui.text(
            Face::Mono,
            11.5,
            gx + 12.0,
            log_y + 42.0,
            my3_muted(),
            &fit_err,
        );

        // Bottom Action Buttons (>=44dp): Close | Open Reports | Export ZIP
        let btn_y = my + mh - 56.0;
        let bw3 = (gw - 16.0) / 3.0;
        button(
            ui,
            &mut self.targets,
            [gx, btn_y, bw3, 44.0],
            "Close",
            Action::CloseDiagnosticsSummary,
            false,
        );
        button(
            ui,
            &mut self.targets,
            [gx + bw3 + 8.0, btn_y, bw3, 44.0],
            "Open Reports",
            Action::OpenReportsFolder,
            false,
        );
        button(
            ui,
            &mut self.targets,
            [gx + (bw3 + 8.0) * 2.0, btn_y, bw3, 44.0],
            "Export ZIP",
            Action::ExportDiagnostics,
            true,
        );
    }

    /// Revamped Settings tab matching `45062.jpg` with 2-column MY3 category cards
    /// and dedicated sub-pages for Video, Launcher, Controls, Experimental, and Diagnostics.
    #[allow(clippy::too_many_arguments)]
    fn draw_settings_page(
        &mut self,
        ui: &mut Ui,
        content_x: f32,
        content_w: f32,
        h: f32,
        compact: bool,
        slide_y: f32,
        ime_top_dp: Option<f32>,
    ) {
        let cat = self.catalog.settings_category;
        if cat == SettingsCategory::Overview {
            ui.text(
                Face::SemiBold,
                20.0,
                content_x,
                62.0 + slide_y,
                my3_text(),
                "Settings",
            );

            let cards: [(Icon, &str, &str, Action); 6] = [
                (
                    Icon::Monitor,
                    "Video Settings",
                    "Rendering, resolution and performance",
                    Action::SettingsCat(SettingsCategory::Video),
                ),
                (
                    Icon::Gear,
                    "Launcher Settings",
                    "Theme customization, profiles, DPI scale & preferences",
                    Action::SettingsCat(SettingsCategory::Launcher),
                ),
                (
                    Icon::Gamepad,
                    "Controls",
                    "HUD touch layout, buttons, sensitivity and profiles",
                    Action::SettingsCat(SettingsCategory::Controls),
                ),
                (
                    Icon::Flask,
                    "Experimental Performance",
                    "Max FPS mode, zero-latency touch & fast chunk upload",
                    Action::SettingsCat(SettingsCategory::Experimental),
                ),
                (
                    Icon::Terminal,
                    "Diagnostics",
                    "Logs, device info and troubleshooting",
                    Action::SettingsCat(SettingsCategory::Diagnostics),
                ),
                (
                    Icon::MicrosoftGrid,
                    "Accounts & Ely.by",
                    "Microsoft, Ely.by & offline player profiles",
                    Action::SettingsCat(SettingsCategory::Account),
                ),
            ];

            let grid_top = 98.0 + slide_y;
            let gap_x = 14.0;
            let gap_y = 12.0;
            let cols = if compact { 1 } else { 2 };
            let card_w = if cols == 2 {
                (content_w - gap_x) * 0.5
            } else {
                content_w
            };
            let card_h = ((h - grid_top - 52.0 - gap_y * 2.0) / 3.0).clamp(68.0, 92.0);

            for (idx, (icon, title, subtitle, action)) in cards.into_iter().enumerate() {
                let col = idx % cols;
                let row = idx / cols;
                let cx = content_x + col as f32 * (card_w + gap_x);
                let cy = grid_top + row as f32 * (card_h + gap_y);
                let rect = [cx, cy, card_w, card_h];

                ui.rounded(cx, cy, card_w, card_h, 8.0, nex_card());
                ui.stroke_rounded(cx, cy, card_w, card_h, 8.0, 2.0, nex_border());

                // Left vector icon + vertical divider line matching 45062.jpg
                let icon_size = 20.0;
                ui.icon(
                    icon,
                    cx + 20.0,
                    cy + (card_h - icon_size) * 0.5,
                    icon_size,
                    nex_primary(),
                );
                ui.rounded(
                    cx + 54.0,
                    cy + card_h * 0.26,
                    1.5,
                    card_h * 0.48,
                    0.75,
                    my3_border(),
                );

                let text_x = cx + 68.0;
                let text_max = (card_w - 82.0).max(60.0);
                let fitted_title = ui.fit_text(Face::SemiBold, 15.5, title, text_max);
                let fitted_sub = ui.fit_text(Face::Regular, 12.5, subtitle, text_max);
                let text_block_y = cy + (card_h - 40.0) * 0.5;
                ui.text(
                    Face::SemiBold,
                    15.5,
                    text_x,
                    text_block_y,
                    my3_text(),
                    &fitted_title,
                );
                ui.text(
                    Face::Regular,
                    12.5,
                    text_x,
                    text_block_y + 22.0,
                    my3_muted(),
                    &fitted_sub,
                );

                self.list_targets.push((rect, action));
                self.targets.push((rect, action));
            }
            return;
        }

        // Sub-category Header Bar with hierarchical Back button
        let header_y = 60.0 + slide_y;
        let back_cat = if cat == SettingsCategory::Theme {
            SettingsCategory::Launcher
        } else {
            SettingsCategory::Overview
        };
        button(
            ui,
            &mut self.targets,
            [content_x, header_y, 96.0, 38.0],
            "← Back",
            Action::SettingsCat(back_cat),
            false,
        );
        let fitted_cat = ui.fit_text(
            Face::SemiBold,
            18.5,
            cat.title(),
            (content_w - 104.0).max(80.0),
        );
        ui.text(
            Face::SemiBold,
            18.5,
            content_x + 100.0,
            header_y + 3.0,
            my3_text(),
            &fitted_cat,
        );

        let has_perf_strip = matches!(
            cat,
            SettingsCategory::Video | SettingsCategory::Experimental
        );
        if has_perf_strip {
            let strip_y = 106.0 + slide_y;
            let strip_h = 44.0;
            let gap = 8.0;
            let c_ref = &self.catalog.config;
            let cols = if cat == SettingsCategory::Video { 4 } else { 3 };
            let pw = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
            button(
                ui,
                &mut self.targets,
                [content_x, strip_y, pw, strip_h],
                "Max FPS (260)",
                Action::ToggleMaxFpsMode,
                c_ref.max_fps_mode,
            );
            button(
                ui,
                &mut self.targets,
                [content_x + pw + gap, strip_y, pw, strip_h],
                "Super Perf",
                Action::ToggleSuperPerf,
                c_ref.super_perf_mode,
            );
            button(
                ui,
                &mut self.targets,
                [content_x + (pw + gap) * 2.0, strip_y, pw, strip_h],
                "60 Hz Battery",
                Action::ToggleBatteryPerf,
                c_ref.battery_perf_mode,
            );
            if cat == SettingsCategory::Video {
                let ren_lbl = format!("GPU: {}", c_ref.renderer.label());
                button(
                    ui,
                    &mut self.targets,
                    [content_x + (pw + gap) * 3.0, strip_y, pw, strip_h],
                    &ren_lbl,
                    Action::Renderer,
                    true,
                );
            }
        }
        let list_top = (if has_perf_strip { 158.0 } else { 106.0 }) + slide_y;
        let list_bottom = h - 42.0;
        let card_h = 64.0;
        let step_y = 72.0;

        let game_home = self.catalog.config.game_home(&self.home);
        let opts = horizon_client::settings::Settings::load(&game_home.join("options.txt"));
        let touch_cfg =
            horizon_client::touch::Settings::load_from(&game_home.join("horizon-touch.json"));

        match cat {
            SettingsCategory::Video => {
                let c = &self.catalog.config;
                let count = 18;
                let extra_ime = if ime_top_dp.is_some() { 180.0 } else { 0.0 };
                let max_scroll =
                    (count as f32 * step_y + extra_ime - (list_bottom - list_top)).max(0.0);
                self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
                self.list_view = Some([list_top, list_bottom, max_scroll]);

                let renderer_str = format!("{} v", c.renderer.label());
                let res_pct = c.render_scale.percent().clamp(25, 100);
                let res_frac = ((res_pct - 25) as f32 / 75.0).clamp(0.0, 1.0);
                let res_str = if self.catalog.editing == Some("render_scale") {
                    self.catalog.render_scale_text.clone()
                } else {
                    format!("{res_pct}%")
                };
                let gui_scale_str = format!("{} ›", c.gui_scale_label());
                let hz_str = format!("{} v", c.device.display_label());
                let aspect_str = format!("{} v", c.screen.aspect.label());
                let orient_str = format!("{} v", c.orientation.label());
                let rd_str = format!("{} chunks", opts.render_distance);
                let rd_frac = ((opts.render_distance - 2) as f32 / 30.0).clamp(0.0, 1.0);
                let sd_str = format!("{} chunks", opts.simulation_distance);
                let sd_frac = ((opts.simulation_distance - 5) as f32 / 27.0).clamp(0.0, 1.0);
                let fov_str = format!("{:.0}°", opts.fov);
                let fov_frac = ((opts.fov - 30.0) / 80.0).clamp(0.0, 1.0);
                let preset_str = format!("{} ›", capitalize(&opts.graphics_preset));
                let fps_str = if opts.max_fps >= 260 {
                    "Unlimited ›".to_owned()
                } else {
                    format!("{} FPS ›", opts.max_fps)
                };
                let clouds_str = match opts.clouds.as_str() {
                    "false" => "Off ›",
                    "fast" => "Fast ›",
                    _ => "Fancy ›",
                };
                let game_anim_off = c.disable_game_animations || touch_cfg.disable_game_animations;

                let rows: [(&str, &str, SettingControl<'_>); 18] = [
                    (
                        "DISPLAY, RESOLUTION & RENDERER PIPELINE",
                        "Hardware GPU backend, 3D resolution scale, refresh rate & display geometry",
                        SettingControl::SectionHeader(c.renderer.label(), Icon::Monitor),
                    ),
                    (
                        "Rendering backend (Vulkan / GLES)",
                        "Hardware GPU driver pipeline used when launching Minecraft",
                        SettingControl::Button(&renderer_str, Action::Renderer, true),
                    ),
                    (
                        "Client resolution scale",
                        "3D framebuffer resolution percentage (also adjustable live in-game via Floating Menu)",
                        if self.catalog.editing == Some("render_scale") {
                            SettingControl::TextField {
                                label: "SCALE %",
                                value: &self.catalog.render_scale_text,
                                hint: "25 - 100%",
                                active: true,
                                action: Action::Field("render_scale"),
                            }
                        } else {
                            SettingControl::Slider {
                                value_label: &res_str,
                                fraction: res_frac,
                                minus_action: Action::RenderScaleDelta(-5),
                                plus_action: Action::RenderScaleDelta(5),
                            }
                        },
                    ),
                    (
                        "GUI scale",
                        "Size of the launcher's buttons, text and cards: Auto, then 1x to 4x like in-game",
                        SettingControl::Button(&gui_scale_str, Action::GuiScale, false),
                    ),
                    (
                        "Display refresh rate",
                        "Preferred Android screen refresh rate (60Hz / 90Hz / 120Hz)",
                        SettingControl::Button(&hz_str, Action::DisplayHz, false),
                    ),
                    (
                        "Display aspect ratio",
                        "Native fullscreen, 16:9 widescreen, 4:3 classic or square",
                        SettingControl::Button(&aspect_str, Action::Aspect, false),
                    ),
                    (
                        "Screen orientation",
                        "Sensor landscape, locked landscape or portrait layout",
                        SettingControl::Button(&orient_str, Action::Orientation, false),
                    ),
                    (
                        "Immersive fullscreen",
                        "Hide Android system navigation bars during launcher and gameplay",
                        SettingControl::Toggle(c.screen.immersive, Action::Immersive),
                    ),
                    (
                        "Avoid camera cutout / notch",
                        "Inset HUD away from punch-hole cameras and curved display edges",
                        SettingControl::Toggle(c.screen.avoid_cutout, Action::Cutout),
                    ),
                    (
                        "IN-GAME GRAPHICS, DISTANCES & MOTION",
                        "Chunk visibility, simulation radius, FOV, framerate & animation controls",
                        SettingControl::SectionHeader("Minecraft Video", Icon::Shaders),
                    ),
                    (
                        "Render Distance",
                        "Visible chunk radius (6–8 chunks recommended on Mali-G52 with shaders)",
                        SettingControl::Slider {
                            value_label: &rd_str,
                            fraction: rd_frac,
                            minus_action: Action::RenderDistDelta(-2),
                            plus_action: Action::RenderDistDelta(2),
                        },
                    ),
                    (
                        "Simulation Distance",
                        "Active entity and block-tick radius around the player",
                        SettingControl::Slider {
                            value_label: &sd_str,
                            fraction: sd_frac,
                            minus_action: Action::SimDistDelta(-1),
                            plus_action: Action::SimDistDelta(1),
                        },
                    ),
                    (
                        "Field of View (FOV)",
                        "Horizontal camera view angle in degrees",
                        SettingControl::Slider {
                            value_label: &fov_str,
                            fraction: fov_frac,
                            minus_action: Action::FovDelta(-5.0),
                            plus_action: Action::FovDelta(5.0),
                        },
                    ),
                    (
                        "Graphics Quality Preset",
                        "Cycle between Fast, Fancy and Fabulous rendering modes",
                        SettingControl::Button(&preset_str, Action::CycleGraphicsPreset, false),
                    ),
                    (
                        "Max Framerate Ceiling",
                        "Cap gameplay FPS to save power or unlock for high-refresh displays",
                        SettingControl::Button(&fps_str, Action::CycleMaxFps, false),
                    ),
                    (
                        "Vertical Sync & Cloud Rendering",
                        "Tap switch to toggle VSync, or cycle Clouds in in-game video options",
                        SettingControl::Toggle(opts.vsync, Action::ToggleVsync),
                    ),
                    (
                        "Menu Background Blur",
                        "Cached zero-lag backdrop blur when opening inventory or pause menus",
                        SettingControl::Toggle(opts.menu_blur > 0, Action::ToggleMenuBlur),
                    ),
                    (
                        "Disable In-Game Animations",
                        "Turn off animated block textures, chunk fade, hand bobbing & UI transitions completely",
                        SettingControl::Toggle(game_anim_off, Action::ToggleGameAnimations),
                    ),
                ];
                let _ = clouds_str;

                ui.set_clip(Some([
                    content_x - 2.0,
                    list_top,
                    content_w + 4.0,
                    (list_bottom - list_top).max(1.0),
                ]));
                for (i, (title, sub, ctrl)) in rows.into_iter().enumerate() {
                    let y = list_top + i as f32 * step_y - self.catalog.scroll;
                    if y + card_h < list_top || y > list_bottom {
                        continue;
                    }
                    draw_setting_card(
                        ui,
                        &mut self.targets,
                        &mut self.list_targets,
                        &mut self.anim,
                        content_x,
                        y,
                        content_w,
                        card_h,
                        title,
                        sub,
                        ctrl,
                    );
                }
                ui.set_clip(None);
            }
            SettingsCategory::Launcher => {
                let c = &self.catalog.config;
                let count = 12;
                let extra_ime = if ime_top_dp.is_some() { 180.0 } else { 0.0 };
                let max_scroll =
                    (count as f32 * step_y + extra_ime - (list_bottom - list_top)).max(0.0);
                if self.catalog.editing == Some("server")
                    && let Some(ime_y) = ime_top_dp
                {
                    let server_y = list_top + 10.0 * step_y - self.catalog.scroll;
                    if server_y + card_h > ime_y - 12.0 {
                        self.catalog.scroll = (list_top + 10.0 * step_y + card_h - (ime_y - 16.0))
                            .clamp(0.0, max_scroll);
                    }
                }
                self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
                self.list_view = Some([list_top, list_bottom, max_scroll]);

                let theme_str = format!("{} ›", c.theme.preset.label());
                let ui_scale_str = format!("{} v", c.ui_scale_label());
                let profile_str = format!("Profile {} v", c.profile + 1);
                let input_str = format!("{} v", c.input_host.label());
                let worker_str = if c.worker_limit == 0 {
                    "Auto (Big.LITTLE Safe) v".to_owned()
                } else {
                    format!("{} threads v", c.worker_limit)
                };
                let cache_str = if c.cache_budget_mib == 0 {
                    "Default (80 MiB) v".to_owned()
                } else {
                    format!("{} MiB v", c.cache_budget_mib)
                };
                let server_str = if c.server.is_empty() {
                    "Singleplayer / Tap to set".to_owned()
                } else {
                    c.server.clone()
                };
                let game_anim_off = c.disable_game_animations || touch_cfg.disable_game_animations;

                let rows: [(&str, &str, SettingControl<'_>); 12] = [
                    (
                        "APPEARANCE, DPI SCALING & MOTION",
                        "Material 3 Expressive theme studio, adaptive phone DPI scaling & animation toggles",
                        SettingControl::SectionHeader(c.theme.preset.label(), Icon::Settings),
                    ),
                    (
                        "Theme",
                        "Preset themes, custom solid/accent colors, multi-stop gradients & light/dark mode",
                        SettingControl::Button(
                            &theme_str,
                            Action::SettingsCat(SettingsCategory::Theme),
                            true,
                        ),
                    ),
                    (
                        "Launcher UI scale (Phone DPI)",
                        "Adapts launcher cards, text and buttons to your screen DPI",
                        SettingControl::Button(&ui_scale_str, Action::UiScale, false),
                    ),
                    (
                        "Disable Launcher Animations",
                        "Turn off page transitions, nav rail slides, shimmer & modal animations in launcher",
                        SettingControl::Toggle(
                            c.disable_launcher_animations,
                            Action::ToggleLauncherAnimations,
                        ),
                    ),
                    (
                        "Disable In-Game Animations",
                        "Turn off animated block textures, chunk fade, view bobbing & HUD animations in-game",
                        SettingControl::Toggle(game_anim_off, Action::ToggleGameAnimations),
                    ),
                    (
                        "PROFILES, WORKER THREADS & STORAGE",
                        "Isolated game profiles, CPU worker threads, RAM cache & direct server launch",
                        SettingControl::SectionHeader(&profile_str, Icon::Folder),
                    ),
                    (
                        "Active game profile",
                        "Each profile isolates its own worlds, mods and options",
                        SettingControl::Button(&profile_str, Action::Profile, false),
                    ),
                    (
                        "Input host mode",
                        "Switch between touchscreen HUD and physical mouse/keyboard",
                        SettingControl::Button(&input_str, Action::InputHost, false),
                    ),
                    (
                        "Chunk worker thread ceiling",
                        "Background worldgen and chunk meshing worker limit",
                        SettingControl::Button(&worker_str, Action::WorkerLimit, false),
                    ),
                    (
                        "Reusable RAM cache budget",
                        "Pooled audio & mesh buffer cache ceiling",
                        SettingControl::Button(&cache_str, Action::CacheBudget, false),
                    ),
                    (
                        "Quick-join server address",
                        "Optional server IP:port to connect immediately on Play",
                        SettingControl::TextField {
                            label: "SERVER IP",
                            value: &c.server,
                            hint: &server_str,
                            active: self.catalog.editing == Some("server"),
                            action: Action::Field("server"),
                        },
                    ),
                    (
                        "Open game & world folders",
                        "Manage saves, resource packs and mods in Android Files",
                        SettingControl::Button("Open Files", Action::GameFiles, false),
                    ),
                ];

                ui.set_clip(Some([
                    content_x - 2.0,
                    list_top,
                    content_w + 4.0,
                    (list_bottom - list_top).max(1.0),
                ]));
                for (i, (title, sub, ctrl)) in rows.into_iter().enumerate() {
                    let y = list_top + i as f32 * step_y - self.catalog.scroll;
                    if y + card_h < list_top || y > list_bottom {
                        continue;
                    }
                    draw_setting_card(
                        ui,
                        &mut self.targets,
                        &mut self.list_targets,
                        &mut self.anim,
                        content_x,
                        y,
                        content_w,
                        card_h,
                        title,
                        sub,
                        ctrl,
                    );
                }
                ui.set_clip(None);
            }
            SettingsCategory::Theme => {
                use horizon_client::ui_theme::{
                    BackgroundMode, GradientDirection, THEME_ACCENT_SWATCHES,
                    THEME_BG_SWATCHES_DARK, THEME_BG_SWATCHES_LIGHT, ThemeAppearance, ThemePreset,
                    color,
                };
                let theme_cfg = self.catalog.config.theme.clone();
                let resolved = theme_cfg.resolve();
                let total_h = if theme_cfg.background_mode == BackgroundMode::Gradient {
                    740.0
                } else {
                    630.0
                };
                let extra_ime = if ime_top_dp.is_some() { 200.0 } else { 0.0 };
                let max_scroll = (total_h + extra_ime - (list_bottom - list_top)).max(0.0);
                if let Some(ime_y) = ime_top_dp {
                    let target_row_y = match self.catalog.editing {
                        Some("theme_accent") => Some(list_top + 370.0),
                        Some("theme_bg" | "theme_surface") => Some(list_top + 454.0),
                        Some("theme_grad_start" | "theme_grad_mid" | "theme_grad_end") => {
                            Some(list_top + 582.0)
                        }
                        _ => None,
                    };
                    if let Some(raw_y) = target_row_y {
                        let vis_y = raw_y - self.catalog.scroll;
                        if vis_y + 56.0 > ime_y - 12.0 {
                            self.catalog.scroll =
                                (raw_y + 56.0 - (ime_y - 16.0)).clamp(0.0, max_scroll);
                        }
                    }
                }
                self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
                self.list_view = Some([list_top, list_bottom, max_scroll]);

                ui.set_clip(Some([
                    content_x - 2.0,
                    list_top,
                    content_w + 4.0,
                    (list_bottom - list_top).max(1.0),
                ]));
                let mut cy = list_top - self.catalog.scroll;

                // 1. Live Interactive Theme Preview Card (with smooth pulse on change)
                let pulse = 0.985 + 0.015 * self.anim.theme_pulse;
                let prev_h = 96.0;
                let pw = content_w * pulse;
                let px = content_x + (content_w - pw) * 0.5;
                if cy + prev_h >= list_top && cy <= list_bottom {
                    ui.rounded(px, cy, pw, prev_h, 16.0, resolved.surface);
                    ui.clipped([px + 2.0, cy + 2.0, pw - 4.0, prev_h - 4.0], |ui| {
                        ui.draw_theme_background(
                            px + 2.0,
                            cy + 2.0,
                            pw - 4.0,
                            prev_h - 4.0,
                            &resolved,
                        );
                    });
                    ui.stroke_rounded(px, cy, pw, prev_h, 16.0, 1.5, resolved.accent);

                    // Mini surface card inside Live Preview
                    let inner_w = (pw - 28.0).max(160.0);
                    let inner_x = px + 14.0;
                    let inner_y = cy + 12.0;
                    ui.rounded(inner_x, inner_y, inner_w, 72.0, 8.0, resolved.surface);
                    ui.stroke_rounded(inner_x, inner_y, inner_w, 72.0, 8.0, 2.0, resolved.border);
                    ui.rounded(
                        inner_x + 12.0,
                        inner_y + 12.0,
                        48.0,
                        22.0,
                        6.0,
                        resolved.accent_soft,
                    );
                    ui.centered_fit(
                        Face::SemiBold,
                        11.0,
                        [inner_x + 12.0, inner_y + 12.0, 48.0, 22.0],
                        resolved.accent,
                        "LIVE",
                    );
                    let p_title = format!(
                        "{} • {} • {}",
                        theme_cfg.preset.label(),
                        if resolved.is_light { "Light" } else { "Dark" },
                        theme_cfg.background_mode.label()
                    );
                    let fit_pt =
                        ui.fit_text(Face::SemiBold, 13.5, &p_title, (inner_w - 190.0).max(80.0));
                    ui.text(
                        Face::SemiBold,
                        13.5,
                        inner_x + 62.0,
                        inner_y + 11.0,
                        resolved.text_primary,
                        &fit_pt,
                    );
                    let p_sub = format!(
                        "Accent {}  •  Background {}",
                        theme_cfg.custom_accent_hex,
                        if resolved.is_gradient {
                            format!(
                                "{} → {}",
                                theme_cfg.gradient_start_hex, theme_cfg.gradient_end_hex
                            )
                        } else {
                            theme_cfg.custom_bg_hex.clone()
                        }
                    );
                    let fit_ps =
                        ui.fit_text(Face::Regular, 11.0, &p_sub, (inner_w - 190.0).max(80.0));
                    ui.text(
                        Face::Regular,
                        11.0,
                        inner_x + 12.0,
                        inner_y + 42.0,
                        resolved.text_muted,
                        &fit_ps,
                    );

                    // Reset to Default button inside Live Preview card
                    let reset_r = [inner_x + inner_w - 118.0, inner_y + 18.0, 106.0, 36.0];
                    button(
                        ui,
                        &mut self.targets,
                        reset_r,
                        "Reset Default",
                        Action::ResetTheme,
                        false,
                    );
                    self.list_targets.push((reset_r, Action::ResetTheme));
                }
                cy += prev_h + 14.0;

                // 2. Appearance Mode (Dark vs Light) & Background Mode (Solid, Gradient, Horizon, Nightly, Custom GIF)
                if cy + 44.0 >= list_top && cy <= list_bottom {
                    let half = (content_w - 10.0) * 0.5;
                    let quarter = (half - 6.0) * 0.5;
                    for (i, (lbl, mode, active)) in [
                        ("Dark", ThemeAppearance::Dark, !resolved.is_light),
                        ("Light", ThemeAppearance::Light, resolved.is_light),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let r = [content_x + i as f32 * (quarter + 6.0), cy, quarter, 38.0];
                        button(
                            ui,
                            &mut self.targets,
                            r,
                            lbl,
                            Action::SetThemeAppearance(mode),
                            active,
                        );
                        self.list_targets
                            .push((r, Action::SetThemeAppearance(mode)));
                    }
                }
                cy += 50.0;
                if cy + 44.0 >= list_top && cy <= list_bottom {
                    let fifth = (content_w - 24.0) / 5.0;
                    for (i, (lbl, bmode, active)) in [
                        (
                            "Solid BG",
                            BackgroundMode::Solid,
                            theme_cfg.background_mode == BackgroundMode::Solid,
                        ),
                        (
                            "Gradient BG",
                            BackgroundMode::Gradient,
                            theme_cfg.background_mode == BackgroundMode::Gradient,
                        ),
                        (
                            "Nex BG",
                            BackgroundMode::Horizon,
                            theme_cfg.background_mode == BackgroundMode::Horizon,
                        ),
                        (
                            "Nightly BG",
                            BackgroundMode::Nightly,
                            theme_cfg.background_mode == BackgroundMode::Nightly,
                        ),
                        (
                            "Custom GIF",
                            BackgroundMode::Custom,
                            theme_cfg.background_mode == BackgroundMode::Custom,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let r = [content_x + i as f32 * (fifth + 6.0), cy, fifth, 38.0];
                        button(
                            ui,
                            &mut self.targets,
                            r,
                            lbl,
                            Action::SetThemeBackgroundMode(bmode),
                            active,
                        );
                        self.list_targets
                            .push((r, Action::SetThemeBackgroundMode(bmode)));
                    }
                }
                cy += 50.0;

                // 3. Preset Themes Grid (3 columns on wide, 2 on compact; a short last row is centred)
                ui.text(
                    Face::SemiBold,
                    12.5,
                    content_x,
                    cy,
                    nex_primary(),
                    "PRESET THEMES",
                );
                cy += 22.0;
                let p_cols = if compact { 2 } else { 3 };
                let p_gap = 8.0;
                let p_h = 54.0;
                let p_total = ThemePreset::ALL.len();
                let p_rows = p_total.div_ceil(p_cols);
                for (idx, preset) in ThemePreset::ALL.into_iter().enumerate() {
                    let col = idx % p_cols;
                    let row = idx / p_cols;
                    // 7 presets in 3 columns leaves a one-tile last row. Keep every
                    // tile the same size and centre a short row, so the leftover
                    // reads as the grid's last item instead of an orphan in the corner.
                    let row_items = p_cols.min(p_total - row * p_cols);
                    let p_w = (content_w - p_gap * (p_cols as f32 - 1.0)) / p_cols as f32;
                    let row_offset = (content_w
                        - (row_items as f32 * p_w + p_gap * (row_items as f32 - 1.0)))
                        * 0.5;
                    let rx = content_x + row_offset + col as f32 * (p_w + p_gap);
                    let ry = cy + row as f32 * (p_h + p_gap);
                    let r = [rx, ry, p_w, p_h];
                    let active = theme_cfg.preset == preset;
                    self.list_targets
                        .push((r, Action::SelectThemePreset(preset)));
                    if ry + p_h >= list_top && ry <= list_bottom {
                        ui.rounded(
                            rx,
                            ry,
                            p_w,
                            p_h,
                            12.0,
                            if active {
                                my3_nav_active()
                            } else {
                                nex_card()
                            },
                        );
                        ui.stroke_rounded(
                            rx,
                            ry,
                            p_w,
                            p_h,
                            12.0,
                            if active { 1.8 } else { 1.0 },
                            if active {
                                nex_primary()
                            } else {
                                nex_border()
                            },
                        );
                        let (p_bg, _, p_acc, _, _, _, _) = preset.palette_rgb();
                        ui.rounded(rx + 10.0, ry + 11.0, 16.0, 16.0, 8.0, color::hex(p_bg, 255));
                        ui.stroke_rounded(
                            rx + 10.0,
                            ry + 11.0,
                            16.0,
                            16.0,
                            8.0,
                            1.2,
                            color::hex(p_acc, 255),
                        );
                        ui.rounded(
                            rx + 20.0,
                            ry + 15.0,
                            12.0,
                            12.0,
                            6.0,
                            color::hex(p_acc, 255),
                        );
                        let fit_lbl = ui.fit_text(Face::SemiBold, 11.8, preset.label(), p_w - 42.0);
                        ui.text(
                            Face::SemiBold,
                            11.8,
                            rx + 36.0,
                            ry + 8.0,
                            my3_text(),
                            &fit_lbl,
                        );
                        let fit_sub =
                            ui.fit_text(Face::Regular, 9.5, preset.subtitle(), p_w - 20.0);
                        ui.text(
                            Face::Regular,
                            9.5,
                            rx + 10.0,
                            ry + 31.0,
                            my3_muted(),
                            &fit_sub,
                        );
                        if let Some(c) = ui.clip_rect(r) {
                            self.targets.push((c, Action::SelectThemePreset(preset)));
                        }
                    }
                }
                cy += p_rows as f32 * (p_h + p_gap) + 8.0;

                // 4. Custom Accent Color Swatches + Hex Input
                ui.text(
                    Face::SemiBold,
                    12.5,
                    content_x,
                    cy,
                    nex_primary(),
                    "CUSTOM ACCENT COLOR",
                );
                cy += 22.0;
                if cy + 52.0 >= list_top && cy <= list_bottom {
                    ui.rounded(content_x, cy, content_w, 50.0, 12.0, nex_card());
                    ui.stroke_rounded(content_x, cy, content_w, 50.0, 8.0, 2.0, nex_border());
                    let sw_size = 30.0;
                    let sw_gap = 8.0;
                    for (i, (rgb, hex_str, _name)) in THEME_ACCENT_SWATCHES.into_iter().enumerate()
                    {
                        let sx = content_x + 12.0 + i as f32 * (sw_size + sw_gap);
                        if sx + sw_size > content_x + content_w - 134.0 {
                            break;
                        }
                        let sr = [sx, cy + 10.0, sw_size, sw_size];
                        let is_sel = theme_cfg.custom_accent_hex.eq_ignore_ascii_case(hex_str);
                        ui.rounded(sr[0], sr[1], sr[2], sr[3], 15.0, color::hex(rgb, 255));
                        if is_sel {
                            ui.stroke_rounded(
                                sr[0] - 2.0,
                                sr[1] - 2.0,
                                sr[2] + 4.0,
                                sr[3] + 4.0,
                                17.0,
                                2.0,
                                my3_text(),
                            );
                        }
                        if let Some(c) = ui.clip_rect(sr) {
                            self.targets.push((c, Action::SelectAccentSwatch(rgb)));
                            self.list_targets.push((c, Action::SelectAccentSwatch(rgb)));
                        }
                    }
                    let hex_btn_r = ui.text_field(
                        content_x + content_w - 126.0,
                        cy + 5.0,
                        114.0,
                        40.0,
                        "ACCENT HEX",
                        &theme_cfg.custom_accent_hex,
                        "#9A7BFF",
                        self.catalog.editing == Some("theme_accent"),
                    );
                    if let Some(c) = ui.clip_rect(hex_btn_r) {
                        self.targets.push((c, Action::Field("theme_accent")));
                    }
                    self.list_targets
                        .push((hex_btn_r, Action::Field("theme_accent")));
                }
                cy += 62.0;

                // 5. Custom Background & Surface Colors
                ui.text(
                    Face::SemiBold,
                    12.5,
                    content_x,
                    cy,
                    nex_primary(),
                    "CUSTOM SOLID BACKGROUND & SURFACE COLORS",
                );
                cy += 22.0;
                if cy + 52.0 >= list_top && cy <= list_bottom {
                    ui.rounded(content_x, cy, content_w, 50.0, 12.0, nex_card());
                    ui.stroke_rounded(content_x, cy, content_w, 50.0, 8.0, 2.0, nex_border());
                    let bg_swatches = if resolved.is_light {
                        THEME_BG_SWATCHES_LIGHT
                    } else {
                        THEME_BG_SWATCHES_DARK
                    };
                    let sw_size = 30.0;
                    let sw_gap = 8.0;
                    for (i, (rgb, hex_str, _name)) in bg_swatches.into_iter().enumerate() {
                        let sx = content_x + 12.0 + i as f32 * (sw_size + sw_gap);
                        if sx + sw_size > content_x + content_w - 238.0 {
                            break;
                        }
                        let sr = [sx, cy + 10.0, sw_size, sw_size];
                        let is_sel = theme_cfg.custom_bg_hex.eq_ignore_ascii_case(hex_str);
                        ui.rounded(sr[0], sr[1], sr[2], sr[3], 15.0, color::hex(rgb, 255));
                        ui.stroke_rounded(
                            sr[0],
                            sr[1],
                            sr[2],
                            sr[3],
                            15.0,
                            if is_sel { 2.0 } else { 1.0 },
                            if is_sel { nex_primary() } else { my3_border() },
                        );
                        if let Some(c) = ui.clip_rect(sr) {
                            self.targets.push((c, Action::SelectBgSwatch(rgb)));
                            self.list_targets.push((c, Action::SelectBgSwatch(rgb)));
                        }
                    }
                    let bg_hex_r = ui.text_field(
                        content_x + content_w - 232.0,
                        cy + 5.0,
                        108.0,
                        40.0,
                        "BG HEX",
                        &theme_cfg.custom_bg_hex,
                        "#13111C",
                        self.catalog.editing == Some("theme_bg"),
                    );
                    if let Some(c) = ui.clip_rect(bg_hex_r) {
                        self.targets.push((c, Action::Field("theme_bg")));
                    }
                    self.list_targets
                        .push((bg_hex_r, Action::Field("theme_bg")));

                    let surf_hex_r = ui.text_field(
                        content_x + content_w - 118.0,
                        cy + 5.0,
                        108.0,
                        40.0,
                        "CARD HEX",
                        &theme_cfg.custom_surface_hex,
                        "#1D192B",
                        self.catalog.editing == Some("theme_surface"),
                    );
                    if let Some(c) = ui.clip_rect(surf_hex_r) {
                        self.targets.push((c, Action::Field("theme_surface")));
                    }
                    self.list_targets
                        .push((surf_hex_r, Action::Field("theme_surface")));
                }
                cy += 62.0;

                // 6. Custom Gradient Direction & Color Stops
                ui.text(
                    Face::SemiBold,
                    12.5,
                    content_x,
                    cy,
                    nex_primary(),
                    "CUSTOM GRADIENT DIRECTION & COLOR STOPS",
                );
                cy += 22.0;
                if cy + 44.0 >= list_top && cy <= list_bottom {
                    let dir_w = (content_w - 18.0) * 0.25;
                    for (i, dir) in GradientDirection::ALL.into_iter().enumerate() {
                        let r = [content_x + i as f32 * (dir_w + 6.0), cy, dir_w, 36.0];
                        button(
                            ui,
                            &mut self.targets,
                            r,
                            dir.label(),
                            Action::SetGradientDirection(dir),
                            theme_cfg.gradient_direction == dir,
                        );
                        self.list_targets
                            .push((r, Action::SetGradientDirection(dir)));
                    }
                }
                cy += 44.0;

                if cy + 54.0 >= list_top && cy <= list_bottom {
                    ui.rounded(content_x, cy, content_w, 50.0, 12.0, nex_card());
                    ui.stroke_rounded(content_x, cy, content_w, 50.0, 8.0, 2.0, nex_border());
                    let stop_w = ((content_w - 36.0) / 3.0).max(80.0);
                    for (i, (lbl, hex_val, field_name)) in [
                        (
                            "Stop 1",
                            theme_cfg.gradient_start_hex.as_str(),
                            "theme_grad_start",
                        ),
                        (
                            if theme_cfg.use_three_stops {
                                "Mid Stop"
                            } else {
                                "Mid (Off)"
                            },
                            theme_cfg.gradient_mid_hex.as_str(),
                            "theme_grad_mid",
                        ),
                        (
                            "End Stop",
                            theme_cfg.gradient_end_hex.as_str(),
                            "theme_grad_end",
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let r = ui.text_field(
                            content_x + 8.0 + i as f32 * (stop_w + 8.0),
                            cy + 5.0,
                            stop_w,
                            40.0,
                            lbl,
                            hex_val,
                            "#1A1333",
                            self.catalog.editing == Some(field_name),
                        );
                        if let Some(c) = ui.clip_rect(r) {
                            self.targets.push((c, Action::Field(field_name)));
                        }
                        self.list_targets.push((r, Action::Field(field_name)));
                    }
                }
                cy += 58.0;

                if cy + 44.0 >= list_top && cy <= list_bottom {
                    let half = (content_w - 8.0) * 0.5;
                    let three_r = [content_x, cy, half, 38.0];
                    button(
                        ui,
                        &mut self.targets,
                        three_r,
                        if theme_cfg.use_three_stops {
                            "3-Stop Gradient: Enabled"
                        } else {
                            "2-Stop Gradient (Tap for 3)"
                        },
                        Action::ToggleGradientThreeStops,
                        theme_cfg.use_three_stops,
                    );
                    self.list_targets
                        .push((three_r, Action::ToggleGradientThreeStops));

                    let mid_lbl = format!(
                        "Mid Stop Position: {:.0}%",
                        theme_cfg.gradient_mid_pos * 100.0
                    );
                    let mid_r = [content_x + half + 8.0, cy, half, 38.0];
                    button(
                        ui,
                        &mut self.targets,
                        mid_r,
                        &mid_lbl,
                        Action::StepGradientMidPos(1),
                        false,
                    );
                    self.list_targets
                        .push((mid_r, Action::StepGradientMidPos(1)));
                }

                ui.set_clip(None);
            }
            SettingsCategory::Controls => {
                let studio_offset = 196.0;
                let count = 26;
                let max_scroll =
                    (studio_offset + count as f32 * step_y - (list_bottom - list_top)).max(0.0);
                self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
                self.list_view = Some([list_top, list_bottom, max_scroll]);

                let style = touch_cfg.control_style;
                let is_mcpe = style == horizon_client::touch::ControlStyle::Mcpe;
                let is_goy = style == horizon_client::touch::ControlStyle::GoyControl;
                let sys_name = style.label();
                let sys_presets = horizon_client::touch::Settings::list_presets(&game_home, style);
                let preset_label = format!(
                    "{} ({} presets) v",
                    touch_cfg.preset_name,
                    sys_presets.len()
                );
                let preset_sub = format!(
                    "{}  •  controls/{}/{}.json{}",
                    touch_cfg.preset_description,
                    style.storage_subdir(),
                    touch_cfg.preset_id,
                    if touch_cfg.is_default_preset() {
                        " (Protected Default)"
                    } else {
                        ""
                    }
                );
                let editor_title = format!("{} Control Editor", sys_name);
                let editor_sub = match style {
                    horizon_client::touch::ControlStyle::Mcpe => {
                        "Customize MCPE controls with exact Minecraft sprites, size, opacity & alignment"
                    }
                    horizon_client::touch::ControlStyle::GoyControl => {
                        "Customize GoyControl buttons, custom keys, toggle, swipe & pass-through"
                    }
                };
                let preset_row_title = format!("{} Preset Selector", sys_name);
                let copy_title = format!("Copy {} Preset ('{}')", sys_name, touch_cfg.preset_name);
                let copy_btn_label = if self.catalog.editing == Some("profile_name")
                    && self.catalog.config.preset_edit_mode == "copy"
                {
                    "Typing Name..."
                } else if self.catalog.editing == Some("profile_desc")
                    && self.catalog.config.preset_edit_mode == "copy"
                {
                    "Typing Desc..."
                } else {
                    "Copy Preset"
                };
                let edit_meta_title = format!("Edit {} Preset Name & Description", sys_name);
                let edit_meta_sub = if touch_cfg.is_default_preset() {
                    "Default layout is protected and cannot be renamed or overwritten; use Copy Preset"
                } else {
                    "Pencil / Edit: rename or update description of the selected user preset"
                };
                let edit_meta_btn = if touch_cfg.is_default_preset() {
                    "Protected"
                } else if self.catalog.editing == Some("profile_name")
                    && self.catalog.config.preset_edit_mode == "edit"
                {
                    "Typing Name..."
                } else if self.catalog.editing == Some("profile_desc")
                    && self.catalog.config.preset_edit_mode == "edit"
                {
                    "Typing Desc..."
                } else {
                    "Edit (Pencil)"
                };

                let mouse_sens = format!("{:.0}%", opts.sensitivity * 200.0);
                let touch_sens = format!("{:.0}%", touch_cfg.sensitivity * 100.0);
                let btn_scale = format!("{:.0}%", touch_cfg.button_scale * 100.0);
                let ptr_size = format!("{:.0}%", touch_cfg.virtual_mouse_pointer_scale * 100.0);
                let gyro_sens = format!("{:.0}%", touch_cfg.gyro_sensitivity * 100.0);
                let touch_sens_frac = ((touch_cfg.sensitivity - 0.20) / 2.30).clamp(0.0, 1.0);
                let btn_scale_frac = ((touch_cfg.button_scale - 0.50) / 1.50).clamp(0.0, 1.0);
                let ptr_size_frac =
                    ((touch_cfg.virtual_mouse_pointer_scale - 0.50) / 1.50).clamp(0.0, 1.0);
                let gyro_sens_frac = ((touch_cfg.gyro_sensitivity - 0.20) / 2.80).clamp(0.0, 1.0);
                let mouse_sens_frac = opts.sensitivity.clamp(0.0, 1.0);
                let scheme_str = touch_cfg.mode.label();
                let zone_str = touch_cfg.joystick_style.move_area.label();
                let invert_y_active = opts.invert_y || touch_cfg.invert_y;
                let sprint_latch_active = opts.toggle_sprint || touch_cfg.sprint_toggle;

                let rows: [(&str, &str, SettingControl<'_>); 26] = [
                    (
                        "LAYOUT STUDIO, IMPORT & EXPORT PRESETS",
                        "Material 3 HUD editor, automatic MCPE/GoyControl file importer & location picker export",
                        SettingControl::SectionHeader(sys_name, Icon::MenuEquals),
                    ),
                    (
                        &editor_title,
                        editor_sub,
                        SettingControl::Button(
                            "Customize Controls",
                            Action::OpenControlEditor,
                            true,
                        ),
                    ),
                    (
                        &preset_row_title,
                        &preset_sub,
                        SettingControl::Button(&preset_label, Action::ControlProfileChooser, false),
                    ),
                    (
                        "Import Controls from File Manager",
                        "Pick a control .json file; auto-detects MCPE or GoyControl and saves to its folder",
                        SettingControl::Button("Import Controls", Action::ImportControlProfile, true),
                    ),
                    (
                        "Export Active Control Preset",
                        "Open system File Manager to choose where to save your exported control .json",
                        SettingControl::Button("Export Controls", Action::ExportControlProfile, false),
                    ),
                    (
                        &copy_title,
                        "Duplicate selected layout into a new independent preset (asks to replace if same name)",
                        if self.catalog.editing == Some("profile_name") {
                            SettingControl::TextField {
                                label: "PRESET NAME",
                                value: &self.catalog.config.custom_profile_name,
                                hint: "Enter preset name",
                                active: true,
                                action: Action::Field("profile_name"),
                            }
                        } else {
                            SettingControl::Button(copy_btn_label, Action::CopyActivePreset, false)
                        },
                    ),
                    (
                        &edit_meta_title,
                        edit_meta_sub,
                        if self.catalog.editing == Some("profile_desc") {
                            SettingControl::TextField {
                                label: "DESCRIPTION",
                                value: &self.catalog.config.custom_profile_desc,
                                hint: "Enter preset description",
                                active: true,
                                action: Action::Field("profile_desc"),
                            }
                        } else {
                            SettingControl::Button(
                                edit_meta_btn,
                                Action::EditActivePresetMeta,
                                false,
                            )
                        },
                    ),
                    (
                        "CAMERA LOOK & AIMING SENSITIVITY",
                        "Touch swipe responsiveness, 3D look multiplier, Y-axis inversion & crosshair mode",
                        SettingControl::SectionHeader("CAMERA", Icon::Shaders),
                    ),
                    (
                        "Sensitivity (Touch Look Speed)",
                        "Direct finger drag camera rotation speed multiplier",
                        SettingControl::Slider {
                            value_label: &touch_sens,
                            fraction: touch_sens_frac,
                            minus_action: Action::TouchSensDelta(-0.10),
                            plus_action: Action::TouchSensDelta(0.10),
                        },
                    ),
                    (
                        "3D Camera Base Sensitivity",
                        "Base in-game 3D look sensitivity stored in options.txt",
                        SettingControl::Slider {
                            value_label: &mouse_sens,
                            fraction: mouse_sens_frac,
                            minus_action: Action::MouseSensDelta(-0.05),
                            plus_action: Action::MouseSensDelta(0.05),
                        },
                    ),
                    (
                        "Invert Y-Axis",
                        "Inverts vertical camera look direction for touch and mouse",
                        SettingControl::Toggle(invert_y_active, Action::ToggleInvertY),
                    ),
                    (
                        "Split Touch (Aim & Look)",
                        "Separates aiming and camera look with center crosshair",
                        SettingControl::Toggle(touch_cfg.crosshair(), Action::ToggleSplitControls),
                    ),
                    (
                        "MOVEMENT, HUD SCALE & ERGONOMICS",
                        "On-screen button scale, thumbstick vs D-Pad, active touch zone & haptics",
                        SettingControl::SectionHeader("ERGONOMICS", Icon::Settings),
                    ),
                    (
                        "HUD Button Scale",
                        "Global size multiplier for on-screen touch buttons",
                        SettingControl::Slider {
                            value_label: &btn_scale,
                            fraction: btn_scale_frac,
                            minus_action: Action::ButtonScaleDelta(-0.10),
                            plus_action: Action::ButtonScaleDelta(0.10),
                        },
                    ),
                    (
                        "Movement Control Scheme",
                        "Switch between classic D-Pad buttons and analog thumb joystick",
                        SettingControl::Button(scheme_str, Action::ToggleControlScheme, false),
                    ),
                    (
                        "Joystick Active Touch Zone",
                        "Choose Follow Finger, Mid-Bottom Left, Right Side, or Fixed origin",
                        SettingControl::Button(zone_str, Action::CycleJoystickZone, false),
                    ),
                    (
                        "Left-Handed HUD Mirroring",
                        "Mirrors movement controls to the right side of the screen",
                        SettingControl::Toggle(touch_cfg.left_handed, Action::ToggleLeftHanded),
                    ),
                    (
                        "Toggle Sprint Mode",
                        "Latch sprint on a single tap instead of holding the sprint button",
                        SettingControl::Toggle(sprint_latch_active, Action::ToggleSprintLatch),
                    ),
                    (
                        "Inventory Walk Controls",
                        "Keep movement controls active while inventory or chest screens are open",
                        SettingControl::Toggle(
                            touch_cfg.inventory_controls,
                            Action::ToggleInventoryControls,
                        ),
                    ),
                    (
                        "Auto-Jump",
                        "Automatically jump when walking up 1-block terrain steps",
                        SettingControl::Toggle(opts.auto_jump, Action::ToggleAutoJump),
                    ),
                    (
                        "Haptic Touch Vibration",
                        "Tactile vibration feedback when pressing HUD buttons and breaking blocks",
                        SettingControl::Toggle(touch_cfg.vibrate, Action::ToggleTouchVibrate),
                    ),
                    (
                        "VIRTUAL MOUSE & GYROSCOPE MOTION",
                        "Windows 11 menu cursor scaling and motion-assisted gyroscope aiming",
                        SettingControl::SectionHeader("POINTER & GYRO", Icon::Play),
                    ),
                    (
                        "Authoritative Virtual Mouse",
                        "Enable virtual mouse pointer in menus and on-demand in GoyControl",
                        SettingControl::Toggle(
                            touch_cfg.virtual_mouse_enabled,
                            Action::ToggleVirtualMouseEnabled,
                        ),
                    ),
                    (
                        "Virtual Cursor Scale",
                        "Adjust size of the Windows 11 virtual mouse arrow in menus",
                        SettingControl::Slider {
                            value_label: &ptr_size,
                            fraction: ptr_size_frac,
                            minus_action: Action::PointerSizeDelta(-0.10),
                            plus_action: Action::PointerSizeDelta(0.10),
                        },
                    ),
                    (
                        "Gyroscope Aiming",
                        "Tilt your phone for fine bow and crosshair aiming adjustments",
                        SettingControl::Toggle(touch_cfg.gyroscope, Action::ToggleGyro),
                    ),
                    (
                        "Gyroscope Sensitivity",
                        "Fine-tune motion tilt speed when Gyroscope Aiming is enabled",
                        SettingControl::Slider {
                            value_label: &gyro_sens,
                            fraction: gyro_sens_frac,
                            minus_action: Action::GyroSensDelta(-0.10),
                            plus_action: Action::GyroSensDelta(0.10),
                        },
                    ),
                ];

                ui.set_clip(Some([
                    content_x - 2.0,
                    list_top,
                    content_w + 4.0,
                    (list_bottom - list_top).max(1.0),
                ]));

                // M3 Expressive Control Engine Hero Selector Cards
                let picker_y = list_top - self.catalog.scroll;
                if picker_y + 66.0 >= list_top && picker_y <= list_bottom {
                    let half_w = (content_w - 10.0) * 0.5;
                    for (i, (title, sub, badge, selected, action)) in [
                        (
                            "MCPE (Default)",
                            "Vanilla touch sprites, D-Pad & thumbstick",
                            "CLASSIC HUD",
                            is_mcpe,
                            Action::SelectControlMode(horizon_client::touch::ControlStyle::Mcpe),
                        ),
                        (
                            "GoyControl",
                            "Custom multi-bind HUD, macros & pass-through",
                            "PRO OVERLAY",
                            is_goy,
                            Action::SelectControlMode(
                                horizon_client::touch::ControlStyle::GoyControl,
                            ),
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let rx = content_x + i as f32 * (half_w + 10.0);
                        let rect = [rx, picker_y, half_w, 66.0];
                        if let Some(c) = ui.clip_rect(rect) {
                            self.targets.push((c, action));
                        }
                        self.list_targets.push((rect, action));
                        ui.rounded(
                            rx,
                            picker_y,
                            half_w,
                            66.0,
                            18.0,
                            if selected {
                                nex_secondary()
                            } else {
                                nex_card()
                            },
                        );
                        ui.stroke_rounded(
                            rx,
                            picker_y,
                            half_w,
                            66.0,
                            10.0,
                            2.0,
                            if selected {
                                nex_primary()
                            } else {
                                nex_border()
                            },
                        );
                        if selected {
                            ui.rounded(rx + 4.0, picker_y + 12.0, 4.0, 42.0, 2.0, nex_primary());
                        }
                        let rad_x = rx + 16.0;
                        let rad_y = picker_y + 23.0;
                        ui.stroke_rounded(
                            rad_x,
                            rad_y,
                            20.0,
                            20.0,
                            10.0,
                            1.8,
                            if selected { nex_primary() } else { my3_muted() },
                        );
                        if selected {
                            ui.rounded(rad_x + 5.0, rad_y + 5.0, 10.0, 10.0, 5.0, nex_primary());
                        }
                        let chip_w = 78.0;
                        let chip_x = rx + half_w - chip_w - 10.0;
                        ui.rounded(
                            chip_x,
                            picker_y + 10.0,
                            chip_w,
                            20.0,
                            10.0,
                            if selected {
                                my3_accent_soft()
                            } else {
                                nex_secondary()
                            },
                        );
                        ui.centered_fit(
                            Face::SemiBold,
                            11.0,
                            [chip_x + 4.0, picker_y + 10.0, chip_w - 8.0, 22.0],
                            if selected { nex_primary() } else { my3_muted() },
                            if selected { "ACTIVE" } else { badge },
                        );
                        let text_x = rx + 44.0;
                        let max_w = (half_w - 134.0).max(56.0);
                        let fitted = ui.fit_text(Face::SemiBold, 14.5, title, max_w);
                        ui.text(
                            Face::SemiBold,
                            14.5,
                            text_x,
                            picker_y + 11.0,
                            my3_text(),
                            &fitted,
                        );
                        let sub_max_w = (half_w - 54.0).max(60.0);
                        let fitted_sub = ui.fit_text(Face::Regular, 11.5, sub, sub_max_w);
                        ui.text(
                            Face::Regular,
                            11.5,
                            text_x,
                            picker_y + 36.0,
                            my3_muted(),
                            &fitted_sub,
                        );
                    }
                }

                // Material Design 3 Control Studio Workbench Card (Two-tier: Full-width Header + 3-Button Action Bar)
                let wb_y = list_top + 74.0 - self.catalog.scroll;
                let wb_h = 114.0;
                if wb_y + wb_h >= list_top && wb_y <= list_bottom {
                    ui.rounded(content_x, wb_y, content_w, wb_h, 10.0, nex_secondary());
                    ui.stroke_rounded(content_x, wb_y, content_w, wb_h, 10.0, 2.0, nex_primary());
                    ui.rounded(
                        content_x + 14.0,
                        wb_y + 12.0,
                        42.0,
                        42.0,
                        13.0,
                        my3_accent_soft(),
                    );
                    ui.icon(
                        Icon::Gamepad,
                        content_x + 25.0,
                        wb_y + 23.0,
                        20.0,
                        nex_primary(),
                    );
                    let studio_hdr = format!(
                        "{} Studio  •  Active Preset: {}",
                        sys_name, touch_cfg.preset_name
                    );
                    let hdr_max = (content_w - 82.0).max(120.0);
                    let fitted_hdr = ui.fit_text(Face::SemiBold, 14.0, &studio_hdr, hdr_max);
                    ui.text(
                        Face::SemiBold,
                        14.0,
                        content_x + 66.0,
                        wb_y + 10.0,
                        my3_text(),
                        &fitted_hdr,
                    );
                    let path_tag = format!(
                        "Storage: {}/{}.json  •  {} buttons",
                        style.storage_subdir(),
                        touch_cfg.preset_id,
                        if is_goy {
                            touch_cfg.custom_buttons.len()
                        } else {
                            14 + touch_cfg.custom_buttons.len()
                        }
                    );
                    let fitted_path = ui.fit_text(Face::Regular, 11.2, &path_tag, hdr_max);
                    ui.text(
                        Face::Regular,
                        11.2,
                        content_x + 66.0,
                        wb_y + 30.0,
                        my3_muted(),
                        &fitted_path,
                    );
                    let fitted_desc =
                        ui.fit_text(Face::Regular, 10.8, &touch_cfg.preset_description, hdr_max);
                    ui.text(
                        Face::Regular,
                        10.8,
                        content_x + 66.0,
                        wb_y + 47.0,
                        nex_primary(),
                        &fitted_desc,
                    );

                    // Studio Quick Action Buttons along the bottom row of the Workbench Card
                    let btn_gap = 8.0;
                    let btn_w_sm = ((content_w - 28.0 - 2.0 * btn_gap) / 3.0).max(76.0);
                    let btn_y_wb = wb_y + 68.0;
                    let r_editor = [content_x + 14.0, btn_y_wb, btn_w_sm, 36.0];
                    let r_import = [r_editor[0] + btn_w_sm + btn_gap, btn_y_wb, btn_w_sm, 36.0];
                    let r_export = [r_import[0] + btn_w_sm + btn_gap, btn_y_wb, btn_w_sm, 36.0];
                    for (rect, lbl, act, primary) in [
                        (r_editor, "Open Editor", Action::OpenControlEditor, true),
                        (r_import, "Import JSON", Action::ImportControlProfile, false),
                        (r_export, "Export Save", Action::ExportControlProfile, false),
                    ] {
                        button(ui, &mut self.targets, rect, lbl, act, primary);
                        self.list_targets.push((rect, act));
                    }
                }

                for (i, (title, sub, ctrl)) in rows.into_iter().enumerate() {
                    let y = list_top + studio_offset + i as f32 * step_y - self.catalog.scroll;
                    if y + card_h < list_top || y > list_bottom {
                        continue;
                    }
                    draw_setting_card(
                        ui,
                        &mut self.targets,
                        &mut self.list_targets,
                        &mut self.anim,
                        content_x,
                        y,
                        content_w,
                        card_h,
                        title,
                        sub,
                        ctrl,
                    );
                }
                ui.set_clip(None);
            }
            SettingsCategory::Experimental => {
                let c = &self.catalog.config;
                let count = 9;
                let max_scroll = (count as f32 * step_y - (list_bottom - list_top)).max(0.0);
                self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
                self.list_view = Some([list_top, list_bottom, max_scroll]);

                let active_mode_badge = if c.super_perf_mode {
                    "Super Perf Active"
                } else if c.battery_perf_mode {
                    "Battery Saver Active"
                } else if c.max_fps_mode {
                    "260 FPS Uncapped"
                } else {
                    "Balanced Default"
                };

                let rows: [(&str, &str, SettingControl<'_>); 9] = [
                    (
                        "PERFORMANCE PROFILES & GPU PIPELINE",
                        "Hardware-tuned presets for Mali-G52 / Adreno GPUs and high-refresh displays",
                        SettingControl::SectionHeader(active_mode_badge, Icon::Flask),
                    ),
                    (
                        "Super Performance Mode",
                        "Aggressive chunk culling, fast clouds, minimal particles & Vulkan batching",
                        SettingControl::Toggle(c.super_perf_mode, Action::ToggleSuperPerf),
                    ),
                    (
                        "Battery Performance Mode",
                        "Caps framerate to 60 FPS with VSync and reduces background worker wakeups",
                        SettingControl::Toggle(c.battery_perf_mode, Action::ToggleBatteryPerf),
                    ),
                    (
                        "Max FPS Mode (Uncapped 260 FPS)",
                        "Disables VSync, unlocks framerate ceiling and requests maximum display Hz",
                        SettingControl::Toggle(c.max_fps_mode, Action::ToggleMaxFpsMode),
                    ),
                    (
                        "LOW-LATENCY INPUT, STREAMING & SCHEDULER",
                        "Direct touch dispatch, 4 MiB chunk upload budget boost & Android ADPF thermal hints",
                        SettingControl::SectionHeader("Engine Tuning", Icon::Gear),
                    ),
                    (
                        "Zero-Latency Touch Pipeline",
                        "Bypasses redundant pointer filtering for instant camera & virtual mouse response",
                        SettingControl::Toggle(
                            c.zero_latency_touch,
                            Action::ToggleZeroLatencyTouch,
                        ),
                    ),
                    (
                        "Fast Chunk Mesh Upload Boost",
                        "Increases per-frame GPU upload budget to 4 MiB to eliminate movement stutter",
                        SettingControl::Toggle(c.fast_chunk_upload, Action::ToggleFastChunkUpload),
                    ),
                    (
                        "Android ADPF Performance Hints",
                        "Sends real-time CPU thermal & frame-work hints to the Android scheduler",
                        SettingControl::Toggle(
                            c.device.performance_hints,
                            Action::PerformanceHints,
                        ),
                    ),
                    (
                        "Detailed GPU Pass Profiling",
                        "Records per-pass GPU timings in diagnostic reports (adds minor overhead)",
                        SettingControl::Toggle(c.device.gpu_profile, Action::GpuProfile),
                    ),
                ];

                ui.set_clip(Some([
                    content_x - 2.0,
                    list_top,
                    content_w + 4.0,
                    (list_bottom - list_top).max(1.0),
                ]));
                for (i, (title, sub, ctrl)) in rows.into_iter().enumerate() {
                    let y = list_top + i as f32 * step_y - self.catalog.scroll;
                    if y + card_h < list_top || y > list_bottom {
                        continue;
                    }
                    draw_setting_card(
                        ui,
                        &mut self.targets,
                        &mut self.list_targets,
                        &mut self.anim,
                        content_x,
                        y,
                        content_w,
                        card_h,
                        title,
                        sub,
                        ctrl,
                    );
                }
                ui.set_clip(None);
            }
            SettingsCategory::Diagnostics => {
                let c = &self.catalog.config;
                let count = 7;
                let max_scroll = (count as f32 * step_y - (list_bottom - list_top)).max(0.0);
                self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);
                self.list_view = Some([list_top, list_bottom, max_scroll]);

                let has_err = self.home.join("android-error.txt").is_file();
                let health_badge = if has_err {
                    "Crash Log Recorded"
                } else {
                    "Runtime Healthy"
                };

                let rows: [(&str, &str, SettingControl<'_>); 7] = [
                    (
                        "RUNTIME HEALTH & CRASH DIAGNOSTICS",
                        "Live engine summary, shader/Vulkan health check, crash logs & ZIP bundle export",
                        SettingControl::SectionHeader(health_badge, Icon::Terminal),
                    ),
                    (
                        "Inspect logs & device summary",
                        "Open interactive Diagnostics & Runtime Health Summary dialog",
                        SettingControl::Button("View Summary", Action::Logs, true),
                    ),
                    (
                        "Export diagnostic report (.zip)",
                        "Packages logs and device info into a local ZIP for troubleshooting",
                        SettingControl::Button("Export ZIP", Action::ExportDiagnostics, false),
                    ),
                    (
                        "FRAME TELEMETRY & WORLD STORAGE",
                        "JSONL frame-time recorder and direct access to profile world saves",
                        SettingControl::SectionHeader("Telemetry & Saves", Icon::Folder),
                    ),
                    (
                        "Record gameplay performance",
                        "Captures frame-time and chunk-build telemetry during Play (up to 30 min)",
                        SettingControl::Toggle(c.record_performance, Action::RecordPerformance),
                    ),
                    (
                        "Export raw performance data (.jsonl)",
                        "Share or inspect recorded frame telemetry in Android Files",
                        SettingControl::Button("Export JSONL", Action::ExportPerformance, false),
                    ),
                    (
                        "World backup & file manager",
                        "Open worlds folder in system Files to back up or copy saves",
                        SettingControl::Button("World Files", Action::WorldFiles, false),
                    ),
                ];

                ui.set_clip(Some([
                    content_x - 2.0,
                    list_top,
                    content_w + 4.0,
                    (list_bottom - list_top).max(1.0),
                ]));
                for (i, (title, sub, ctrl)) in rows.into_iter().enumerate() {
                    let y = list_top + i as f32 * step_y - self.catalog.scroll;
                    if y + card_h < list_top || y > list_bottom {
                        continue;
                    }
                    draw_setting_card(
                        ui,
                        &mut self.targets,
                        &mut self.list_targets,
                        &mut self.anim,
                        content_x,
                        y,
                        content_w,
                        card_h,
                        title,
                        sub,
                        ctrl,
                    );
                }
                ui.set_clip(None);
            }
            SettingsCategory::Account => {
                let status_line = self.login.status(&self.catalog.config.name);
                let active_name = self
                    .login
                    .profile
                    .clone()
                    .unwrap_or_else(|| self.catalog.config.name.clone());
                let saved_count = self.login.saved_accounts.len();
                let mut cur_y = list_top;

                // 1. Active Account Obsidian Status Banner
                let banner_h = 74.0;
                ui.rounded(content_x, cur_y, content_w, banner_h, 8.0, nex_secondary());
                ui.stroke_rounded(
                    content_x,
                    cur_y,
                    content_w,
                    banner_h,
                    8.0,
                    2.0,
                    if self.login.signed_in {
                        nex_primary()
                    } else {
                        mc_diamond_accent()
                    },
                );
                ui.avatar_head_2d(content_x + 14.0, cur_y + 15.0, 44.0, &active_name);
                let act_btn_w = if compact { 104.0 } else { 128.0 };
                let right_zone = if self.login.signed_in {
                    act_btn_w * 2.0 + 28.0
                } else {
                    act_btn_w + 20.0
                };
                let info_max = (content_w - 72.0 - right_zone).max(90.0);
                let fit_name = ui.fit_text(Face::SemiBold, 16.5, &active_name, info_max);
                ui.text(
                    Face::SemiBold,
                    16.5,
                    content_x + 68.0,
                    cur_y + 13.0,
                    my3_text(),
                    &fit_name,
                );
                let sub_acct = format!("{status_line}  •  {saved_count} saved account(s)");
                let fit_sub = ui.fit_text(Face::Regular, 12.2, &sub_acct, info_max);
                ui.text(
                    Face::Regular,
                    12.2,
                    content_x + 68.0,
                    cur_y + 39.0,
                    my3_muted(),
                    &fit_sub,
                );
                let btn_y = cur_y + (banner_h - 44.0) * 0.5;
                if self.login.signed_in {
                    button(
                        ui,
                        &mut self.targets,
                        [content_x + content_w - act_btn_w * 2.0 - 20.0, btn_y, act_btn_w, 44.0],
                        "Saved Accounts",
                        Action::SavedAccounts,
                        false,
                    );
                    button(
                        ui,
                        &mut self.targets,
                        [content_x + content_w - act_btn_w - 12.0, btn_y, act_btn_w, 44.0],
                        "Sign Out",
                        Action::SignOut,
                        false,
                    );
                } else {
                    button(
                        ui,
                        &mut self.targets,
                        [content_x + content_w - act_btn_w - 12.0, btn_y, act_btn_w, 44.0],
                        "Saved Accounts",
                        Action::SavedAccounts,
                        false,
                    );
                }
                cur_y += banner_h + 10.0;

                // 2. Crystal-clear Error Alert Banner (if an auth or network error occurred)
                if let Some(err_msg) = self.error.as_deref() {
                    let err_h = 48.0;
                    let danger = horizon_client::ui_theme::active_theme().danger;
                    ui.rounded(content_x, cur_y, content_w, err_h, 8.0, my3_cancel_bg());
                    ui.stroke_rounded(content_x, cur_y, content_w, err_h, 8.0, 2.0, danger);
                    ui.text_clipped(
                        Face::SemiBold,
                        12.0,
                        content_x + 14.0,
                        cur_y + 15.0,
                        content_w - 28.0,
                        my3_text(),
                        &format!("Account Error: {err_msg}"),
                    );
                    cur_y += err_h + 10.0;
                }

                // 3. Provider Cards: Microsoft / Ely.by / Offline (2px obsidian frames, >=44dp buttons)
                let providers: [(&str, &str, &str, Action, bool); 3] = [
                    (
                        "Microsoft / Xbox Live",
                        "Sign in with your official Mojang & Xbox Live account for online servers",
                        "Microsoft Sign-In",
                        Action::MicrosoftAccount,
                        true,
                    ),
                    (
                        "Ely.by Account",
                        "Sign in with Ely.by credentials & 2FA for custom skins and Ely.by servers",
                        "Ely.by Sign-In",
                        Action::ElySignIn,
                        true,
                    ),
                    (
                        "Offline Player Profile",
                        "Set a local username for singleplayer worlds and offline LAN sessions",
                        "Offline Profile",
                        Action::OfflineAccount,
                        false,
                    ),
                ];
                let p_card_h = 68.0;
                for (title, sub, cta, act, hi) in providers {
                    if cur_y + p_card_h > list_bottom + 8.0 {
                        break;
                    }
                    ui.rounded(content_x, cur_y, content_w, p_card_h, 8.0, nex_card());
                    ui.stroke_rounded(
                        content_x,
                        cur_y,
                        content_w,
                        p_card_h,
                        8.0,
                        2.0,
                        if hi { nex_primary() } else { nex_border() },
                    );
                    let cta_w = 178.0f32.min(content_w * 0.42);
                    let t_max = (content_w - cta_w - 36.0).max(90.0);
                    let fit_t = ui.fit_text(Face::SemiBold, 15.5, title, t_max);
                    let fit_s = ui.fit_text(Face::Regular, 12.5, sub, t_max);
                    ui.text(Face::SemiBold, 15.5, content_x + 16.0, cur_y + 11.0, my3_text(), &fit_t);
                    ui.text(Face::Regular, 12.5, content_x + 16.0, cur_y + 36.0, my3_muted(), &fit_s);
                    button(
                        ui,
                        &mut self.targets,
                        [
                            content_x + content_w - cta_w - 14.0,
                            cur_y + (p_card_h - 44.0) * 0.5,
                            cta_w,
                            44.0,
                        ],
                        cta,
                        act,
                        hi,
                    );
                    cur_y += p_card_h + 10.0;
                }
            }
            SettingsCategory::Overview => {}
        }
    }

    pub(super) fn activate(&mut self, events: &ActiveEventLoop) -> Result<()> {
        if self.session_worker.is_some() && self.chooser.is_none() && !self.exit_confirmation {
            return Ok(());
        }
        let (Some(r), Some(gui)) = (&self.renderer, &self.gui) else {
            return Ok(());
        };
        let mut b = HudBatch::new([r.config.width, r.config.height]);
        let ui = Ui::mobile(&gui.atlas, &mut b, (0.0, 0.0));
        let p = self.focus.and_then(|index| self.targets.get(index)).map_or(
            [
                self.cursor.0 as f32 / ui.density,
                self.cursor.1 as f32 / ui.density,
            ],
            |([x, y, w, h], _)| [x + w / 2.0, y + h / 2.0],
        );
        let action = self
            .targets
            .iter()
            .rev()
            .find(|([x, y, w, h], _)| {
                (*x..*x + *w).contains(&p[0]) && (*y..*y + *h).contains(&p[1])
            })
            .map(|(_, a)| *a);
        if crate::documents::busy() {
            return Ok(());
        }
        if self.catalog.busy()
            && !matches!(
                action,
                Some(
                    Action::PauseCatalogDownload
                        | Action::CancelCatalogDownload
                        | Action::Page(_)
                        | Action::Account
                )
            )
        {
            return Ok(());
        }
        self.feedback = action.map(|action| (action, std::time::Instant::now()));
        self.focus = None;
        if action.is_some() && horizon_client::official_install::ready(&self.home) {
            let audio = self.audio.get_or_insert_with(|| {
                let mut audio = horizon_client::audio::Audio::new(
                    &self.home.join(".local/horizon-client/26.3"),
                );
                let settings = horizon_client::settings::Settings::load(
                    &self
                        .catalog
                        .config
                        .game_home(&self.home)
                        .join("options.txt"),
                );
                audio.master = settings.volumes[0];
                let mut volumes = settings.volumes;
                volumes[0] = 1.0;
                horizon_client::settings::set_source_volumes(volumes);
                audio
            });
            audio.play_button_click();
        }
        let page_before = self.catalog.page;
        let category_before = self.catalog.settings_category;
        match action {
            Some(Action::PauseInstall) => {
                let next = !self.install_paused.load(Ordering::Relaxed);
                self.install_paused.store(next, Ordering::Relaxed);
            }
            Some(Action::CancelInstall) => {
                self.install_cancelled.store(true, Ordering::Relaxed);
                self.install_paused.store(false, Ordering::Relaxed);
                self.worker = None;
                self.catalog.status = "Game preparation cancelled.".into();
            }
            Some(Action::PauseCatalogDownload) => {
                self.catalog.toggle_pause();
            }
            Some(Action::CancelCatalogDownload) => {
                self.catalog.cancel_download();
            }
            Some(Action::ConfirmExit) => {
                events.exit();
            }
            Some(Action::RequestExit) => {
                self.exit_confirmation = true;
            }
            Some(Action::AccountQuickMenu) => {
                self.quick_menu = true;
            }
            Some(Action::CloseQuickMenu) => {
                self.quick_menu = false;
            }
            Some(Action::QuickProfile) => {
                self.quick_menu = false;
                self.catalog.page = Page::Account;
                self.catalog.scroll = 0.0;
                self.transition();
            }
            Some(Action::QuickSettings) => {
                self.quick_menu = false;
                self.catalog.page = Page::NexSettings;
                self.catalog.scroll = 0.0;
                self.transition();
            }
            Some(Action::QuickCosmetics) => {
                self.quick_menu = false;
                self.catalog.status = "Cosmetics arrive in a later build.".into();
            }
            Some(Action::QuickRedeem) => {
                self.quick_menu = false;
                self.catalog.status = "Redeem codes arrive in a later build.".into();
            }
            Some(Action::QuickHelp) => {
                self.quick_menu = false;
                self.catalog.status = "Help opens in a later build.".into();
            }
            Some(Action::ToggleNotifications) => {
                // The panel animates itself; the page behind it must not move.
                self.notifications ^= true;
            }
            Some(Action::CloseNotifications) => self.notifications = false,
            Some(Action::CloseNotificationsButton) => self.notifications = false,
            Some(Action::ToggleSocialMenu) => {
                self.social_menu ^= true;
            }
            Some(Action::CloseSocialMenu) => self.social_menu = false,
            Some(Action::SocialLink(index)) => {
                self.social_menu = false;
                let (label, url) = SOCIAL_LINKS[index as usize % SOCIAL_LINKS.len()];
                self.catalog.status = if crate::platform::open_url(url) {
                    format!("{label} opened in browser.")
                } else {
                    format!("No browser available to open {label}.")
                }
                .into();
            }
            Some(Action::ClearNotifications) => self.notifications_cleared = true,
            Some(Action::ViewAllNotifications) => {
                self.notifications = false;
                self.catalog.page = Page::News;
                self.transition();
            }
            Some(Action::AskLogOut) => {
                self.logout_confirm = true;
            }
            Some(Action::CancelLogOut) => {
                self.logout_confirm = false;
            }
            Some(Action::ConfirmLogOut) => {
                self.logout_confirm = false;
                self.session_ready = false;
                self.prepared_session = None;
                self.session_worker = None;
                self.login.sign_out();
                self.refresh_wardrobe_account();
                self.catalog.status = "Signed out of Nex.".into();
            }
            Some(Action::ToggleDarkBackground) => {
                self.catalog.config.dark_background = !self.catalog.config.dark_background;
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::ToggleCharacterOnTop) => {
                self.catalog.config.character_on_top = !self.catalog.config.character_on_top;
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::FriendsTab(tab)) => {
                self.friends_tab = tab;
            }
            Some(Action::FriendAction(row)) => {
                self.catalog.status = format!("The friends service is not connected yet (row {}).", row + 1);
            }
            Some(Action::AddFriend) => {
                self.catalog.status = "Adding friends arrives with the friends service.".into();
            }
            Some(Action::OpenNews) => {
                self.catalog.page = Page::News;
                self.catalog.scroll = 0.0;
                self.transition();
            }
            Some(Action::CloseNews) => {
                self.catalog.page = Page::Play;
                self.catalog.scroll = 0.0;
                self.transition();
            }
            Some(Action::NewsUpdate) => {
                self.catalog.page = Page::Play;
                self.catalog.scroll = 0.0;
                self.transition();
                self.catalog.status = "Checking for an update...".into();
            }
            Some(Action::ChangeCape) => {
                self.catalog.status = "Capes arrive in a later build.".into();
            }
            Some(Action::ChangePassword) => {
                self.catalog.status = "Your password is managed by your Microsoft account.".into();
            }
            Some(Action::ManageSubscription) => {
                self.catalog.status = "Subscriptions arrive in a later build.".into();
            }
            Some(Action::DeleteAccount) => {
                self.catalog.status = "Account deletion arrives in a later build.".into();
            }
            Some(Action::SettingsCat(cat)) => {
                self.catalog.settings_category = cat;
                // The compact settings screen opens the full one on the category
                // it just asked for.
                if self.catalog.page == Page::NexSettings {
                    self.catalog.page = Page::Settings;
                }
                self.catalog.scroll = 0.0;
                self.transition();
            }
            Some(Action::OpenProject(index)) => {
                if let Some(project) = self.catalog.results.get(index).cloned() {
                    self.catalog
                        .open_project_modal(&self.home, project, None, Some(index));
                }
            }
            Some(Action::OpenBundledProject(id)) => {
                if let Some((_, title, desc)) = horizon_client::mod_list::ANDROID_BUNDLED
                    .iter()
                    .find(|(bid, _, _)| *bid == id)
                {
                    let project = crate::browser::Project {
                        source: crate::browser::SourceId::Horizon,
                        id: (*id).to_owned(),
                        slug: (*id).to_owned(),
                        title: (*title).to_owned(),
                        summary: (*desc).to_owned(),
                        author: "Nex Built-in".into(),
                        downloads: 0,
                        icon: None,
                        page: String::new(),
                        kind: crate::browser::Kind::Mod,
                        license: "MIT / Apache-2.0".into(),
                        game_versions: vec![crate::browser::GAME.into()],
                        loaders: vec!["horizon".into()],
                    };
                    self.catalog
                        .open_project_modal(&self.home, project, Some(id), None);
                }
            }
            Some(Action::CloseProjectModal) => {
                self.catalog.project_modal = None;
                self.catalog.modal_worker = None;
            }
            Some(Action::SelectModalVersion(v_idx)) => {
                if let Some(modal) = &mut self.catalog.project_modal {
                    modal.selected_version = v_idx;
                }
            }
            Some(Action::InstallModalProject) => {
                if let Some(modal) = self.catalog.project_modal.take() {
                    self.catalog.modal_worker = None;
                    if let Some(id) = modal.bundled_id {
                        self.toggle_bundled_mod(id)?;
                    } else if let Some(idx) = modal.catalog_index {
                        self.catalog.install(&self.home, idx);
                    }
                }
            }
            Some(Action::UiScale) => self.open_chooser(chooser::Kind::UiScale),
            Some(Action::GuiScale) => self.open_chooser(chooser::Kind::GuiScale),
            Some(Action::ChooseUiScale(pct)) => {
                self.catalog.config.ui_scale_percent = pct;
                horizon_client::ui_theme::set_ui_scale_percent(pct);
                self.catalog.config.save(&self.home)?;
                self.chooser = None;
                self.catalog.status = format!(
                    "Launcher UI scale set to {}.",
                    self.catalog.config.ui_scale_label()
                );
            }
            // Video settings mutations
            Some(Action::RenderScaleDelta(delta)) => {
                let next_pct = (self.catalog.config.render_scale.percent() as i32 + delta)
                    .clamp(25, 100) as u32;
                let scale = crate::display::RenderScale::new(next_pct);
                self.catalog.config.render_scale = scale;
                let _ = self.catalog.config.save(&self.home);
                crate::display::set_scale(scale);
                self.modify_game_settings(|s| {
                    s.horizon.resolution_scale = next_pct;
                });
                self.modify_touch_settings(|t| {
                    t.resolution_scale_percent = next_pct;
                });
            }
            Some(Action::RenderDistDelta(delta)) => {
                self.modify_game_settings(|s| {
                    s.render_distance = (s.render_distance + delta).clamp(2, 32);
                });
            }
            Some(Action::SimDistDelta(delta)) => {
                self.modify_game_settings(|s| {
                    s.simulation_distance = (s.simulation_distance + delta).clamp(5, 32);
                });
            }
            Some(Action::FovDelta(delta)) => {
                self.modify_game_settings(|s| {
                    s.fov = (s.fov + delta).clamp(30.0, 110.0);
                });
            }
            Some(Action::CycleMaxFps) => {
                let mut now_uncapped = false;
                self.modify_game_settings(|s| {
                    s.max_fps = match s.max_fps {
                        0..=45 => 60,
                        46..=75 => 90,
                        76..=105 => 120,
                        106..=200 => 260,
                        _ => 30,
                    };
                    if s.max_fps >= 260 {
                        s.vsync = false;
                        s.horizon.present_mode = horizon_client::graphics::PresentMode::Immediate;
                        s.inactivity_fps_limit = "minimized".into();
                        now_uncapped = true;
                    }
                });
                self.catalog.config.max_fps_mode = now_uncapped;
                if now_uncapped {
                    self.catalog.config.battery_perf_mode = false;
                }
                let _ = self.catalog.config.save(&self.home);
            }
            Some(Action::CycleGraphicsPreset) => {
                self.modify_game_settings(|s| {
                    s.graphics_preset = match s.graphics_preset.as_str() {
                        "fast" => "fancy".into(),
                        "fancy" => "fabulous".into(),
                        _ => "fast".into(),
                    };
                });
            }
            Some(Action::ToggleVsync) => {
                let mut vsync_now = false;
                let mut fps_now = 120;
                self.modify_game_settings(|s| {
                    s.vsync = !s.vsync;
                    vsync_now = s.vsync;
                    fps_now = s.max_fps;
                    s.horizon.present_mode = if s.vsync {
                        horizon_client::graphics::PresentMode::Fifo
                    } else {
                        horizon_client::graphics::PresentMode::Immediate
                    };
                });
                if vsync_now {
                    self.catalog.config.max_fps_mode = false;
                } else if fps_now >= 260 {
                    self.catalog.config.max_fps_mode = true;
                    self.catalog.config.battery_perf_mode = false;
                }
                let _ = self.catalog.config.save(&self.home);
            }
            Some(Action::ToggleSmoothLighting) => {
                self.modify_game_settings(|s| s.smooth_lighting = !s.smooth_lighting);
            }
            Some(Action::CycleClouds) => {
                self.modify_game_settings(|s| {
                    s.clouds = match s.clouds.as_str() {
                        "false" => "fast".into(),
                        "fast" => "true".into(),
                        _ => "false".into(),
                    };
                });
            }
            Some(Action::ToggleMenuBlur) => {
                self.modify_game_settings(|s| {
                    s.menu_blur = if s.menu_blur > 0 { 0 } else { 4 };
                });
            }
            // Experimental settings mutations
            Some(Action::ToggleSuperPerf) => {
                self.catalog.config.super_perf_mode = !self.catalog.config.super_perf_mode;
                if self.catalog.config.super_perf_mode {
                    self.catalog.config.battery_perf_mode = false;
                    self.catalog.config.renderer = crate::catalog::RendererMode::Vulkan;
                }
                horizon_client::ui_theme::motion::set_reduced_motion(
                    self.catalog.config.super_perf_mode || self.catalog.config.battery_perf_mode,
                );
                self.catalog.config.save(&self.home)?;
                self.catalog.config.apply_experimental_to_game(&self.home);
                self.catalog.status = if self.catalog.config.super_perf_mode {
                    "Super Performance Mode enabled: fast chunk culling, minimal particles & Vulkan batching."
                } else {
                    "Super Performance Mode disabled."
                }
                .into();
            }
            Some(Action::ToggleBatteryPerf) => {
                self.catalog.config.battery_perf_mode = !self.catalog.config.battery_perf_mode;
                if self.catalog.config.battery_perf_mode {
                    self.catalog.config.super_perf_mode = false;
                    self.catalog.config.max_fps_mode = false;
                    self.catalog.config.device.display_hz = 60;
                } else if self.catalog.config.device.display_hz == 60 {
                    self.catalog.config.device.display_hz = 0;
                }
                crate::device_runtime::configure(self.catalog.config.device);
                horizon_client::ui_theme::motion::set_reduced_motion(
                    self.catalog.config.super_perf_mode || self.catalog.config.battery_perf_mode,
                );
                self.catalog.config.save(&self.home)?;
                self.catalog.config.apply_experimental_to_game(&self.home);
                self.catalog.status = if self.catalog.config.battery_perf_mode {
                    "Battery Performance Mode enabled: 60 FPS cap with VSync and balanced workers."
                } else {
                    "Battery Performance Mode disabled."
                }
                .into();
            }
            Some(Action::ToggleMaxFpsMode) => {
                self.catalog.config.max_fps_mode = !self.catalog.config.max_fps_mode;
                if self.catalog.config.max_fps_mode {
                    self.catalog.config.battery_perf_mode = false;
                    if self.catalog.config.device.display_hz < 120 {
                        self.catalog.config.device.display_hz = 120;
                    }
                } else {
                    if self.catalog.config.device.display_hz == 120 {
                        self.catalog.config.device.display_hz = 0;
                    }
                    self.modify_game_settings(|s| {
                        s.max_fps = 120;
                        s.vsync = true;
                        s.horizon.present_mode = horizon_client::graphics::PresentMode::Auto;
                    });
                }
                crate::device_runtime::configure(self.catalog.config.device);
                self.catalog.config.save(&self.home)?;
                self.catalog.config.apply_experimental_to_game(&self.home);
                self.catalog.status = if self.catalog.config.max_fps_mode {
                    "Max FPS Mode enabled: 260 FPS uncapped with VSync disabled and high-refresh requested."
                } else {
                    "Max FPS Mode disabled (balanced 120 FPS default restored)."
                }
                .into();
            }
            Some(Action::ToggleZeroLatencyTouch) => {
                self.catalog.config.zero_latency_touch = !self.catalog.config.zero_latency_touch;
                self.catalog.config.save(&self.home)?;
                self.catalog.config.apply_experimental_to_game(&self.home);
                self.catalog.status = if self.catalog.config.zero_latency_touch {
                    "Zero-Latency Touch Pipeline active: zero deadzone on look and virtual mouse."
                } else {
                    "Standard touch pipeline active."
                }
                .into();
            }
            Some(Action::ToggleFastChunkUpload) => {
                self.catalog.config.fast_chunk_upload = !self.catalog.config.fast_chunk_upload;
                self.catalog.config.save(&self.home)?;
                self.catalog.config.apply_experimental_to_game(&self.home);
                self.catalog.status = if self.catalog.config.fast_chunk_upload {
                    "Fast Chunk Mesh Upload Boost active."
                } else {
                    "Standard chunk mesh upload active."
                }
                .into();
            }
            // Controls & Control Editor actions
            Some(Action::SelectControlMode(style)) => {
                let game_home = self.catalog.config.game_home(&self.home);
                let mut touch = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                touch.switch_control_system(&game_home, style);
                self.catalog.status = format!(
                    "Control Mode set to {} (Active preset: '{}').",
                    style.label(),
                    touch.preset_name
                );
            }
            Some(Action::OpenControlEditor) => {
                let game_home = self.catalog.config.game_home(&self.home);
                let mut tc = horizon_client::touch::TouchControls::default();
                tc.settings = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                tc.open_editor();
                self.control_editor = Some(tc);
            }
            Some(Action::CloseControlEditor) => {
                if let Some(mut tc) = self.control_editor.take() {
                    let game_home = self.catalog.config.game_home(&self.home);
                    if !tc.settings.is_default_preset() {
                        let _ = tc.settings.save_replace_preset(&game_home);
                    } else {
                        let _ = tc.settings.save_to(&game_home.join("horizon-touch.json"));
                    }
                    self.catalog.status = format!(
                        "Saved {} preset '{}'.",
                        tc.settings.control_style.label(),
                        tc.settings.preset_name
                    );
                }
            }
            Some(Action::ControlProfileChooser) => {
                self.open_chooser(chooser::Kind::ControlProfile);
            }
            Some(Action::ChooseControlProfile(idx)) => {
                let game_home = self.catalog.config.game_home(&self.home);
                let mut touch = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                let style = touch.control_style;
                let presets = horizon_client::touch::Settings::list_presets(&game_home, style);
                if let Some(meta) = presets.get(idx as usize) {
                    touch.select_preset(&game_home, style, &meta.id);
                    self.catalog.status = format!(
                        "Selected {} preset '{}' ({}).",
                        style.label(),
                        meta.name,
                        meta.description
                    );
                }
                self.chooser = None;
            }
            Some(Action::CopyActivePreset) => {
                let game_home = self.catalog.config.game_home(&self.home);
                let touch = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                self.catalog.config.preset_edit_mode = "copy".into();
                self.catalog.config.custom_profile_name = format!("{} Copy", touch.preset_name);
                self.catalog.config.custom_profile_desc = touch.preset_description.clone();
                self.catalog.editing = Some("profile_name");
                crate::platform::show(&self.catalog.config.custom_profile_name);
                self.catalog.status = format!(
                    "Step 1/2: Enter new {} preset name and press Enter.",
                    touch.control_style.label()
                );
            }
            Some(Action::EditActivePresetMeta) => {
                let game_home = self.catalog.config.game_home(&self.home);
                let touch = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                if touch.is_default_preset() {
                    self.catalog.status = format!(
                        "{} Default preset is protected and cannot be renamed or overwritten. Use 'Copy Preset' to create an editable copy.",
                        touch.control_style.label()
                    );
                } else {
                    self.catalog.config.preset_edit_mode = "edit".into();
                    self.catalog.config.custom_profile_name = touch.preset_name.clone();
                    self.catalog.config.custom_profile_desc = touch.preset_description.clone();
                    self.catalog.editing = Some("profile_name");
                    crate::platform::show(&self.catalog.config.custom_profile_name);
                    self.catalog.status = format!(
                        "Step 1/2: Edit {} preset name and press Enter.",
                        touch.control_style.label()
                    );
                }
            }
            Some(Action::SaveControlProfileAsNew) => {
                let game_home = self.catalog.config.game_home(&self.home);
                let touch = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                self.catalog.config.preset_edit_mode = "copy".into();
                self.catalog.config.custom_profile_name = format!("{} Copy", touch.preset_name);
                self.catalog.config.custom_profile_desc = touch.preset_description.clone();
                self.catalog.editing = Some("profile_name");
                crate::platform::show(&self.catalog.config.custom_profile_name);
                self.catalog.status = format!(
                    "Step 1/2: Enter new {} preset name and press Enter.",
                    touch.control_style.label()
                );
            }
            Some(Action::ConfirmReplaceDuplicatePreset) => {
                if let Some((_, name, desc)) = self.catalog.duplicate_preset_confirm.take() {
                    let game_home = self.catalog.config.game_home(&self.home);
                    let mut touch = horizon_client::touch::Settings::load_from(
                        &game_home.join("horizon-touch.json"),
                    );
                    if let Ok(meta) = touch.save_or_replace_preset_by_name(&game_home, &name, &desc)
                    {
                        self.catalog.status = format!(
                            "Replaced {} preset '{}' (controls/{}/{}.json).",
                            meta.system.label(),
                            meta.name,
                            meta.system.storage_subdir(),
                            meta.id
                        );
                    }
                }
            }
            Some(Action::CancelReplaceDuplicatePreset) => {
                self.catalog.duplicate_preset_confirm = None;
                self.catalog.status = "Cancelled replacing existing control preset.".into();
            }
            Some(Action::ExportControlProfile) => {
                let game_home = self.catalog.config.game_home(&self.home);
                let touch = horizon_client::touch::Settings::load_from(
                    &game_home.join("horizon-touch.json"),
                );
                let clean = horizon_client::touch::Settings::sanitize_profile_name(&touch.preset_id);
                let suggested_name = format!("horizon-controls-{clean}.json");
                if let Ok(saved_path) = touch.export_profile(&self.home, &game_home, &touch.preset_id) {
                    self.catalog.fm_clipboard = Some((vec![saved_path], false));
                }
                match serde_json::to_vec_pretty(&touch) {
                    Ok(bytes) => {
                        match crate::documents::begin_control_export(
                            game_home.clone(),
                            suggested_name.clone(),
                            bytes,
                        ) {
                            Ok(()) => {
                                self.catalog.status = format!(
                                    "Select where to save '{}' (also saved in controls/{}/ and copied to clipboard).",
                                    suggested_name,
                                    touch.control_style.storage_subdir()
                                );
                            }
                            Err(_) => {
                                self.catalog.status = format!(
                                    "Saved '{}' in controls/{}/{}.json and copied to File Manager clipboard.",
                                    suggested_name,
                                    touch.control_style.storage_subdir(),
                                    touch.preset_id
                                );
                            }
                        }
                    }
                    Err(e) => self.catalog.status = e.to_string(),
                }
            }
            Some(Action::ImportControlProfile) => {
                let game_home = self.catalog.config.game_home(&self.home);
                horizon_client::touch::Settings::ensure_system_storage(
                    &game_home,
                    horizon_client::touch::ControlStyle::Mcpe,
                );
                horizon_client::touch::Settings::ensure_system_storage(
                    &game_home,
                    horizon_client::touch::ControlStyle::GoyControl,
                );
                match crate::documents::begin_control_import(game_home) {
                    Ok(()) => {
                        self.catalog.status =
                            "Pick a control .json file — Nex will auto-detect MCPE or GoyControl and save it in the right folder."
                                .into();
                    }
                    Err(err) => {
                        self.catalog.status = err;
                    }
                }
            }
            Some(Action::MouseSensDelta(delta)) => {
                self.modify_game_settings(|s| {
                    s.sensitivity = (s.sensitivity + delta).clamp(0.05, 1.0);
                });
            }
            Some(Action::TouchSensDelta(delta)) => {
                self.modify_touch_settings(|t| {
                    t.sensitivity = (t.sensitivity + delta).clamp(0.10, 3.0);
                });
            }
            Some(Action::VirtualMouseSpeedDelta(delta)) => {
                self.modify_touch_settings(|t| {
                    t.virtual_mouse_sensitivity =
                        (t.virtual_mouse_sensitivity + delta).clamp(0.25, 3.0);
                });
            }
            Some(Action::ButtonScaleDelta(delta)) => {
                self.modify_touch_settings(|t| {
                    t.button_scale = (t.button_scale + delta).clamp(0.60, 1.60);
                });
            }
            Some(Action::ToggleControlScheme) => {
                self.modify_touch_settings(|t| {
                    t.mode = match t.mode {
                        horizon_client::touch::Mode::Crosshair => horizon_client::touch::Mode::Tap,
                        horizon_client::touch::Mode::Tap => horizon_client::touch::Mode::Dpad,
                        horizon_client::touch::Mode::Dpad => horizon_client::touch::Mode::Crosshair,
                    };
                });
            }
            Some(Action::ToggleSplitControls) => {
                self.modify_touch_settings(|t| t.toggle_split_touch());
            }
            Some(Action::ToggleSprintLatch) => {
                self.modify_touch_settings(|t| t.sprint_toggle = !t.sprint_toggle);
            }
            Some(Action::ToggleLeftHanded) => {
                self.modify_touch_settings(|t| t.left_handed = !t.left_handed);
            }
            Some(Action::ToggleInvertY) => {
                let mut next = false;
                self.modify_game_settings(|s| {
                    s.invert_y = !s.invert_y;
                    next = s.invert_y;
                });
                self.modify_touch_settings(|t| t.invert_y = next);
            }
            Some(Action::ToggleGyro) => {
                self.modify_touch_settings(|t| t.gyroscope = !t.gyroscope);
            }
            Some(Action::GyroSensDelta(delta)) => {
                self.modify_touch_settings(|t| {
                    t.gyro_sensitivity = (t.gyro_sensitivity + delta).clamp(0.10, 3.0);
                });
            }
            Some(Action::ToggleVirtualMouseEnabled) => {
                self.modify_touch_settings(|t| {
                    t.virtual_mouse_enabled = !t.virtual_mouse_enabled;
                });
            }
            Some(Action::PointerSizeDelta(delta)) => {
                self.modify_touch_settings(|t| {
                    t.virtual_mouse_pointer_scale =
                        (t.virtual_mouse_pointer_scale + delta).clamp(0.50, 2.00);
                });
            }
            Some(Action::CycleJoystickZone) => {
                self.modify_touch_settings(|t| {
                    t.joystick_style.move_area = t.joystick_style.move_area.next();
                });
            }
            Some(Action::ToggleTouchVibrate) => {
                self.modify_touch_settings(|t| t.vibrate = !t.vibrate);
            }
            Some(Action::ToggleAutoJump) => {
                self.modify_game_settings(|s| s.auto_jump = !s.auto_jump);
            }
            Some(Action::ToggleInventoryControls) => {
                self.modify_touch_settings(|t| t.inventory_controls = !t.inventory_controls);
            }
            Some(Action::Immersive) => {
                self.catalog.config.screen.immersive ^= true;
                self.catalog.config.save(&self.home)?;
                self.configure_screen();
            }
            Some(Action::Cutout) => {
                self.catalog.config.screen.avoid_cutout ^= true;
                self.catalog.config.save(&self.home)?;
                self.configure_screen();
            }
            Some(Action::Aspect) => self.open_chooser(chooser::Kind::Aspect),
            Some(Action::ChooseAspect(aspect)) => {
                self.catalog.config.screen.aspect = aspect;
                self.catalog.config.save(&self.home)?;
                self.configure_screen();
                self.chooser = None;
            }
            Some(Action::CacheBudget) => self.open_chooser(chooser::Kind::CacheBudget),
            Some(Action::ChooseCacheBudget(mib)) => {
                self.catalog.config.cache_budget_mib = mib.min(1024);
                self.catalog.config.save(&self.home)?;
                self.chooser = None;
                self.catalog.status = "Disposable cache budget saved. Applies on next Play; not a total RAM or VRAM limit.".into();
            }
            Some(Action::ToggleBundled(id)) => {
                self.toggle_bundled_mod(id)?;
            }
            Some(Action::GameFiles) => {
                self.catalog.status = if crate::platform::open_documents(crate::document_store::ROOT) {
                    "Game files opened. Worlds, mods, packs, shaders and reports are available here."
                } else { "Open system Files > Nex Launcher." }.into();
            }
            Some(Action::WorldFiles) => {
                let id = crate::document_store::folder_id(self.catalog.config.profile, "worlds");
                self.catalog.status = if crate::platform::open_documents(&id) {
                    "Copy a complete world folder to back up or import. Finish copying before Play; never replace an existing world silently."
                } else { "Open system Files > Nex Launcher > Worlds. Copy complete world folders while the game is closed." }.into();
            }
            Some(Action::WorkerLimit) => self.open_chooser(chooser::Kind::WorkerLimit),
            Some(Action::ChooseWorkerLimit(limit)) => {
                self.catalog.config.worker_limit = limit.min(64);
                self.catalog.config.save(&self.home)?;
                self.chooser = None;
                self.catalog.status = "Chunk worker ceiling saved. Applies on the next Play; other engine threads are unchanged.".into();
            }
            Some(Action::DisplayHz) => self.open_chooser(chooser::Kind::DisplayHz),
            Some(Action::ChooseDisplayHz(hz)) => {
                self.catalog.config.device.display_hz = hz;
                self.catalog.config.device.sanitize();
                self.catalog.config.save(&self.home)?;
                crate::device_runtime::configure(self.catalog.config.device);
                self.chooser = None;
            }
            Some(Action::PerformanceHints) => {
                self.catalog.config.device.performance_hints ^= true;
                self.catalog.status="ADPF gives Android CPU frame-work hints on supported devices. It does not cap FPS or guarantee a speedup.".into();
                self.catalog.config.save(&self.home)?;
                crate::device_runtime::configure(self.catalog.config.device);
            }
            Some(Action::GpuProfile) => {
                self.catalog.config.device.gpu_profile ^= true;
                self.catalog.status="Detailed GPU profiling records diagnostics and has overhead. Reports remain on this device.".into();
                self.catalog.config.save(&self.home)?;
                crate::device_runtime::configure(self.catalog.config.device);
            }

            Some(Action::ShaderSource(origin)) => {
                self.catalog.config.shader_source = origin;
                self.catalog.config.save(&self.home)?;
                self.catalog.offset = 0;
                self.catalog.scroll = 0.0;
                self.catalog.browse(&self.home);
            }
            Some(Action::ModSource(origin)) => {
                self.catalog.config.mod_source = origin;
                self.catalog.config.save(&self.home)?;
                self.catalog.offset = 0;
                self.catalog.scroll = 0.0;
                self.catalog.browse(&self.home);
            }
            Some(Action::SetCompilerMode(mode)) => {
                self.catalog.compiler_mode = mode;
                self.transition();
            }
            Some(Action::CompilerRunQuery) => {
                crate::platform::hide();
                self.catalog.run_compiler_from_query(&self.home);
            }
            Some(Action::CompilerPortLocal(idx)) => {
                self.catalog.run_compiler_on_local(&self.home, idx);
            }
            Some(Action::OpenFolder(kind)) => {
                crate::platform::hide();
                let rel_dir = match kind {
                    horizon_client::content_files::Kind::Mods => "horizon-mods",
                    horizon_client::content_files::Kind::Packs => "resourcepacks",
                    horizon_client::content_files::Kind::Shaders => "shaderpacks",
                };
                self.catalog.page = crate::catalog::Page::Installed;
                self.catalog.installed_sub_tab = crate::catalog::InstalledSubTab::FileManager;
                self.catalog.fm_navigate(&self.home, rel_dir.to_owned());
                self.transition();
                self.catalog.status = format!("Opened '{rel_dir}' in Profile File Manager.");
            }
            Some(Action::Import(kind)) => {
                crate::platform::hide();
                let home = self.catalog.config.game_home(&self.home);
                if let Err(e) = crate::documents::begin(kind, home) {
                    self.catalog.status = e;
                }
            }
            Some(Action::ToggleSection(i)) => {
                self.catalog.sections[i] = !self.catalog.sections[i];
                self.catalog.scroll = 0.0;
            }
            Some(Action::ToggleLocal(i)) => self.catalog.toggle_local(&self.home, i),
            Some(Action::DeleteLocal(i)) => {
                self.catalog.pending_delete = self.catalog.local.get(i).cloned();
                if let Some(item) = &self.catalog.pending_delete {
                    self.chooser = Some(super::chooser::Chooser::confirm_delete(item.file.clone()));
                }
            }
            Some(Action::ConfirmDeleteLocal) => {
                self.catalog.remove_local(&self.home);
                self.chooser = None;
            }
            Some(Action::Repository) => {
                self.catalog.status = if crate::platform::open_repository() {
                    "Repository opened in browser."
                } else {
                    "No browser available to open the repository."
                }
                .into();
            }
            Some(Action::Discord) => {
                self.catalog.status = if crate::platform::open_url("https://discord.gg/CjyWBu2mC7")
                {
                    "Discord opened in browser."
                } else {
                    "No browser available to open Discord."
                }
                .into();
            }
            Some(Action::Account) => {
                self.catalog.editing = None;
                crate::platform::hide();
                self.login.refresh_status();
                self.login.visible = true;
                self.login.offline = false;
                self.login.ely = false;
                if self.login.signed_in {
                    // Already signed in: open the selector, with the current
                    // Microsoft/Ely.by account called out, instead of asking
                    // the player to choose a provider again.
                    self.login.providers = false;
                    self.login.choosing = true;
                    self.login.account_offset = 0;
                } else {
                    self.login.providers = true;
                    self.login.choosing = false;
                }
            }
            Some(Action::AddAccount) => {
                self.login.choosing = false;
                self.login.providers = true;
                self.login.offline = false;
                self.login.ely = false;
                self.login.visible = true;
            }
            Some(Action::OfflineAccount | Action::MicrosoftAccount) => {
                self.login.providers = false;
                self.login.offline = matches!(action, Some(Action::OfflineAccount));
                self.login.ely = false;
                self.login.choosing = false;
                self.login.visible = true;
            }
            Some(Action::SavedAccounts) => {
                self.login.providers = false;
                self.login.refresh_status();
                self.login.choosing = true;
                self.login.ely = false;
            }
            Some(Action::SavedPage(next)) => {
                if next && self.login.account_offset + 3 < self.login.saved_accounts.len() {
                    self.login.account_offset += 3;
                } else if !next {
                    self.login.account_offset = self.login.account_offset.saturating_sub(3);
                }
            }
            Some(Action::SelectAccount(index)) => {
                let mut accounts = crate::account::Accounts::load();
                if let Some(account) = self.login.saved_accounts.get(index)
                    && accounts.accounts.iter().any(|a| a.key() == account.key())
                {
                    accounts.selected = Some(account.key());
                    accounts.save()?;
                }
                self.session_ready = false;
                self.prepared_session = None;
                self.session_worker = None;
                self.login.refresh_status();
                self.refresh_wardrobe_account();
            }
            Some(Action::SelectOffline) => {
                self.catalog.config.save(&self.home)?;
                self.catalog.editing = None;
                crate::platform::hide();
                self.login.hide();
                let mut accounts = crate::account::Accounts::load();
                accounts.selected = None;
                accounts.save()?;
                self.session_ready = false;
                self.prepared_session = None;
                self.session_worker = None;
                self.login.choosing = false;
                self.login.refresh_status();
                self.refresh_wardrobe_account();
            }
            Some(Action::ElySignIn) => {
                self.login.providers = false;
                self.login.close();
                self.login.ely = true;
                self.login.visible = true;
            }
            Some(Action::SubmitEly) => {
                self.catalog.editing = None;
                crate::platform::hide();
                self.session_ready = false;
                self.prepared_session = None;
                self.session_worker = None;
                if !self.login.pending() {
                    self.login.start_ely();
                }
            }
            Some(Action::CloseLogin) => {
                self.login.hide();
                crate::platform::hide();
                self.catalog.editing = None;
                self.refresh_wardrobe_account();
            }
            Some(Action::DeviceSignIn) => {
                self.session_ready = false;
                self.prepared_session = None;
                self.session_worker = None;
                self.login
                    .start_device(&self.catalog.config.microsoft_client_id);
            }
            Some(Action::CopyLoginCode) => self.login.copy_code(),
            Some(Action::CancelLogin) => {
                self.login.close();
                self.login.visible = true;
            }
            Some(Action::ReviewApp) => self.login.review_app(),
            Some(Action::SignIn) => {
                self.session_ready = false;
                self.prepared_session = None;
                self.session_worker = None;
                self.login.start(&self.catalog.config.microsoft_client_id);
            }
            Some(Action::SignOut) => {
                self.session_ready = false;
                self.prepared_session = None;
                self.session_worker = None;
                self.login.sign_out();
                self.refresh_wardrobe_account();
            }
            Some(Action::LoginLink) => self.login.open_link(),
            Some(Action::Page(page)) => {
                if page == Page::Skins {
                    self.wardrobe.open(
                        &self.catalog.config.name,
                        &self.catalog.config.microsoft_client_id,
                    );
                }
                self.catalog.editing = None;
                self.catalog.project_modal = None;
                self.catalog.modal_worker = None;
                if crate::platform::active() {
                    crate::platform::hide();
                }
                if page == Page::Settings && self.catalog.page == Page::Settings {
                    self.catalog.settings_category = SettingsCategory::Overview;
                }
                self.catalog.page = page;
                self.catalog.scroll = 0.0;
                self.fling = None;
                self.error = None;
                self.catalog.offset = 0;
                self.catalog.browse(&self.home);
            }
            Some(Action::Play) => self.action(events)?,
            Some(Action::ServerConnect(index)) => {
                if let Some(server) = crate::server_browser::INDIA.get(index) {
                    self.catalog.editing = None;
                    crate::platform::hide();
                    self.pending_server = Some(server.address.to_owned());
                    self.catalog.status = format!("Joining {} on the next launch...", server.name);
                    self.action(events)?;
                }
            }
            Some(Action::JoinTypedAddress) => {
                let address = self.catalog.server_query.trim().to_owned();
                if !address.is_empty() {
                    self.catalog.editing = None;
                    crate::platform::hide();
                    self.pending_server = Some(address.clone());
                    self.catalog.status = format!("Joining {address} on the next launch...");
                    self.action(events)?;
                }
            }
            Some(Action::ServerRefresh) => self.servers.forget(),
            Some(Action::WardrobeKind(cape)) => {
                self.wardrobe.set_tab(cape);
                self.catalog.scroll = 0.0;
            }
            Some(Action::WardrobeSelect(index)) => self.wardrobe.select(index),
            Some(Action::WardrobeImport) => self.wardrobe.import(),
            Some(Action::WardrobeCloud) => self
                .wardrobe
                .cloud(&self.catalog.config.microsoft_client_id, None),
            Some(Action::WardrobeUpload) => self.wardrobe.cloud(
                &self.catalog.config.microsoft_client_id,
                Some(wardrobe::CloudAction::Upload),
            ),
            Some(Action::WardrobeActivateCape(index)) => self.wardrobe.cloud(
                &self.catalog.config.microsoft_client_id,
                Some(wardrobe::CloudAction::Cape(index)),
            ),
            Some(Action::WardrobeUseCloud) => self.wardrobe.use_cloud(),
            Some(Action::WardrobeModel) => self.wardrobe.model(),
            Some(Action::WardrobeRotate(direction)) => {
                self.wardrobe.camera.rotate(-direction as f32 * 25.0, 0.0);
                self.wardrobe.preview();
            }
            Some(Action::WardrobeZoom(inward)) => {
                self.wardrobe
                    .camera
                    .zoom(if inward { 1.15 } else { 1.0 / 1.15 });
                self.wardrobe.preview();
            }
            Some(Action::WardrobeHideCape) => self.wardrobe.hide_cape(),
            Some(Action::Search) => {
                crate::platform::hide();
                self.catalog.offset = 0;
                self.catalog.scroll = 0.0;
                self.catalog.search(&self.home);
            }
            Some(Action::FinishNameEdit) => {
                if self.catalog.editing == Some("name") {
                    self.refresh_wardrobe_account();
                }
                self.catalog.editing = None;
                crate::platform::hide();
                self.catalog.config.touch_name_changed();
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::Field(name)) => {
                if let Some(value) = self.login.field(name) {
                    self.catalog.editing = Some(name);
                    if name == "ely_password" || name == "ely_otp" {
                        crate::platform::show_secret(value);
                    } else {
                        crate::platform::show(value);
                    }
                    return Ok(());
                }
                if name == "render_scale" {
                    self.catalog.render_scale_text =
                        self.catalog.config.render_scale.percent().to_string();
                    self.chooser = None;
                }
                self.catalog.editing = Some(name);
                let initial = match name {
                    "name" => &self.catalog.config.name,
                    "profile_name" => &self.catalog.config.custom_profile_name,
                    "profile_desc" => &self.catalog.config.custom_profile_desc,
                    "server" => &self.catalog.config.server,
                    "render_scale" => &self.catalog.render_scale_text,
                    "client_id" => &self.catalog.config.microsoft_client_id,
                    "theme_bg" => &self.catalog.config.theme.custom_bg_hex,
                    "theme_surface" => &self.catalog.config.theme.custom_surface_hex,
                    "theme_accent" => &self.catalog.config.theme.custom_accent_hex,
                    "theme_grad_start" => &self.catalog.config.theme.gradient_start_hex,
                    "theme_grad_mid" => &self.catalog.config.theme.gradient_mid_hex,
                    "theme_grad_end" => &self.catalog.config.theme.gradient_end_hex,
                    "installed_search" => &self.catalog.installed_query,
                    "server_search" => &self.catalog.server_query,
                    "compiler_query" => &self.catalog.compiler_query,
                    "fm_rename" | "fm_new_folder" => &self.catalog.fm_input_text,
                    _ => &self.catalog.query,
                };
                crate::platform::show(initial);
            }
            Some(Action::Install(i)) => self.catalog.install(&self.home, i),
            Some(Action::Next) => {
                let is_horizon_paged = self.catalog.page == Page::Mods
                    || (self.catalog.page == Page::Shaders
                        && self.catalog.config.shader_source
                            == crate::shader_catalog::Origin::Horizon);
                if is_horizon_paged {
                    let bundled_count = if self.catalog.page == Page::Mods {
                        let query = self.catalog.query.trim().to_lowercase();
                        horizon_client::mod_list::ANDROID_BUNDLED
                            .iter()
                            .filter(|(id, title, _)| {
                                query.is_empty()
                                    || id.contains(&query)
                                    || title.to_lowercase().contains(&query)
                            })
                            .count()
                    } else {
                        0
                    };
                    let cat_count = self
                        .catalog
                        .results
                        .iter()
                        .filter(|p| {
                            !(self.catalog.page == Page::Mods
                                && p.source == crate::browser::SourceId::Horizon
                                && horizon_client::mod_list::ANDROID_BUNDLED
                                    .iter()
                                    .any(|(id, _, _)| *id == p.id))
                        })
                        .count();
                    let total = bundled_count + cat_count;
                    if self.catalog.offset + crate::catalog::CATALOG_PAGE_SIZE < total {
                        self.catalog.offset += crate::catalog::CATALOG_PAGE_SIZE;
                        self.catalog.scroll = 0.0;
                    }
                } else if self.catalog.results.len() >= crate::catalog::CATALOG_PAGE_SIZE {
                    self.catalog.offset += crate::catalog::CATALOG_PAGE_SIZE;
                    self.catalog.scroll = 0.0;
                    self.catalog.search(&self.home);
                }
            }
            Some(Action::Previous) => {
                if self.catalog.offset >= crate::catalog::CATALOG_PAGE_SIZE {
                    self.catalog.offset -= crate::catalog::CATALOG_PAGE_SIZE;
                    self.catalog.scroll = 0.0;
                    let is_horizon_paged = self.catalog.page == Page::Mods
                        || (self.catalog.page == Page::Shaders
                            && self.catalog.config.shader_source
                                == crate::shader_catalog::Origin::Horizon);
                    if !is_horizon_paged {
                        self.catalog.search(&self.home);
                    }
                }
            }
            Some(Action::Profile) => self.open_chooser(chooser::Kind::Profile),
            Some(Action::Renderer) => self.open_chooser(chooser::Kind::Renderer),
            Some(Action::RenderScale) => self.open_chooser(chooser::Kind::RenderScale),
            Some(Action::ChooseRenderScale(scale)) => {
                self.catalog.config.render_scale = scale;
                self.catalog.config.save(&self.home)?;
                self.chooser = None;
                crate::display::set_scale(scale);
            }
            Some(Action::Orientation) => self.open_chooser(chooser::Kind::Orientation),
            Some(Action::InputHost) => self.open_chooser(chooser::Kind::InputHost),
            Some(Action::ChooseInputHost(mode)) => {
                self.catalog.config.input_host = mode;
                self.catalog.config.save(&self.home)?;
                self.chooser = None;
                crate::configure_input_mode(mode);
            }
            Some(Action::ChooseOrientation(mode)) => {
                self.catalog.config.orientation = mode;
                self.catalog.config.save(&self.home)?;
                self.chooser = None;
                crate::platform::set_orientation(mode);
            }
            Some(Action::ChooseRenderer(mode)) => {
                self.catalog.config.renderer = mode;
                self.catalog.config.save(&self.home)?;
                self.chooser = None;
            }
            Some(Action::ChooseProfile(profile)) => {
                std::fs::create_dir_all(if profile == 0 {
                    self.home.clone()
                } else {
                    self.home
                        .join("profiles")
                        .join(format!("profile-{profile}"))
                })?;
                self.catalog.config.profile = profile;
                self.catalog.config.save(&self.home)?;
                self.catalog.refresh(&self.home);
                self.chooser = None;
            }
            Some(Action::Dismiss) => {
                self.exit_confirmation = false;
                self.chooser = None;
                if self.session_worker.is_none() {
                    self.session_ready = false;
                    self.prepared_session = None;
                }
            }
            Some(Action::Logs) => {
                self.catalog.status = crate::diagnostics::summary(&self.home);
                if let Ok(error) = std::fs::read_to_string(self.home.join("android-error.txt")) {
                    self.catalog.status = format!(
                        "Last handled error: {}. {}",
                        crate::diagnostics::redact(&error),
                        self.catalog.status
                    );
                }
                self.diagnostics_modal_open = true;
            }
            Some(Action::CloseDiagnosticsSummary) => {
                self.diagnostics_modal_open = false;
            }
            Some(Action::OpenReportsFolder) => {
                self.diagnostics_modal_open = false;
                self.catalog.status = if crate::platform::open_documents("reports") {
                    "Opened Reports folder in system Files.".into()
                } else {
                    "Reports are saved under Nex Launcher > Reports.".into()
                };
            }
            Some(Action::ToggleLauncherAnimations) => {
                self.catalog.config.disable_launcher_animations =
                    !self.catalog.config.disable_launcher_animations;
                horizon_client::ui_theme::motion::set_launcher_animations_disabled(
                    self.catalog.config.disable_launcher_animations,
                );
                self.catalog.config.save(&self.home)?;
                self.catalog.status = if self.catalog.config.disable_launcher_animations {
                    "Launcher animations disabled (instant page & modal transitions)."
                } else {
                    "Launcher animations enabled."
                }
                .into();
            }
            Some(Action::ToggleGameAnimations) => {
                let next = !self.catalog.config.disable_game_animations;
                self.catalog.config.disable_game_animations = next;
                horizon_client::ui_theme::motion::set_game_animations_disabled(next);
                self.catalog.config.save(&self.home)?;
                self.catalog.config.apply_experimental_to_game(&self.home);
                self.modify_touch_settings(|t| t.disable_game_animations = next);
                self.catalog.status = if next {
                    "In-game animations disabled (static textures, instant FOV/menus, no view bobbing)."
                } else {
                    "In-game animations enabled."
                }
                .into();
            }
            Some(Action::ExportDiagnostics) if self.diagnostic_export.is_none() => {
                let home = self.home.clone();
                let (sender, receiver) = mpsc::channel();
                self.diagnostic_export = Some(receiver);
                self.catalog.status =
                    "Preparing local diagnostic ZIP. No upload; review before sharing.".into();
                std::thread::spawn(move || {
                    let result = crate::diagnostics::export(&home).map(|p| {
                        p.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    });
                    let _ = sender.send(result);
                });
            }
            Some(Action::ExportDiagnostics) => {}
            Some(Action::RecordPerformance) => {
                self.catalog.config.record_performance = !self.catalog.config.record_performance;
                if !self.catalog.config.record_performance {
                    crate::performance::stop();
                }
                self.catalog.config.save(&self.home)?;
                self.catalog.status = if self.catalog.config.record_performance {
                    "Recording starts on Play. Detailed timings add overhead. Return here to save the report."
                } else { "Performance recording off." }.into();
            }
            Some(Action::ExportPerformance) => {
                self.catalog.status = match crate::performance::export(&self.home) {
                    Ok(()) => "Reports opened in Files. Copy or share a report from there.".into(),
                    Err(e) => e,
                };
            }
            Some(Action::SelectThemePreset(preset)) => {
                self.catalog.config.theme.apply_preset(preset);
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
                self.catalog.status = format!("Applied '{}' theme.", preset.label());
            }
            Some(Action::SetThemeAppearance(appearance)) => {
                self.catalog.config.theme.appearance = appearance;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
                self.catalog.status = format!("Switched to {}.", appearance.label());
            }
            Some(Action::SetThemeBackgroundMode(mode)) => {
                let was_custom = self.catalog.config.theme.background_mode
                    == horizon_client::ui_theme::BackgroundMode::Custom;
                self.catalog.config.theme.background_mode = mode;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
                self.catalog.status = format!("Background style set to {}.", mode.label());
                // Custom GIF: pick a file the first time, or when Custom is tapped again.
                if mode == horizon_client::ui_theme::BackgroundMode::Custom
                    && (was_custom
                        || !(horizon_client::ui_theme::custom_background_loaded()
                            || custom_background_file_exists(&self.home)))
                {
                    match crate::documents::begin_into_dir(self.home.join("backgrounds")) {
                        Ok(()) => {
                            self.catalog.status =
                                "Choose a GIF for your custom background (photos are ignored)."
                                    .into();
                        }
                        Err(error) => self.catalog.status = error,
                    }
                }
            }
            Some(Action::SetGradientDirection(dir)) => {
                self.catalog.config.theme.gradient_direction = dir;
                self.catalog.config.theme.background_mode =
                    horizon_client::ui_theme::BackgroundMode::Gradient;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
                self.catalog.status = format!("Gradient direction set to {}.", dir.label());
            }
            Some(Action::ToggleGradientThreeStops) => {
                self.catalog.config.theme.use_three_stops =
                    !self.catalog.config.theme.use_three_stops;
                self.catalog.config.theme.background_mode =
                    horizon_client::ui_theme::BackgroundMode::Gradient;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::StepGradientMidPos(dir)) => {
                let cur = self.catalog.config.theme.gradient_mid_pos;
                let next = if dir >= 0 {
                    if cur < 0.35 {
                        0.50
                    } else if cur < 0.65 {
                        0.75
                    } else {
                        0.25
                    }
                } else if cur > 0.65 {
                    0.50
                } else {
                    0.25
                };
                self.catalog.config.theme.gradient_mid_pos = next;
                self.catalog.config.theme.background_mode =
                    horizon_client::ui_theme::BackgroundMode::Gradient;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::SelectAccentSwatch(rgb)) => {
                self.catalog.config.theme.custom_accent_hex =
                    horizon_client::ui_theme::format_hex_color(rgb);
                self.catalog.config.theme.preset = horizon_client::ui_theme::ThemePreset::Custom;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::SelectBgSwatch(rgb)) => {
                self.catalog.config.theme.custom_bg_hex =
                    horizon_client::ui_theme::format_hex_color(rgb);
                self.catalog.config.theme.preset = horizon_client::ui_theme::ThemePreset::Custom;
                self.catalog.config.theme.background_mode =
                    horizon_client::ui_theme::BackgroundMode::Solid;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::SelectGradStartSwatch(rgb)) => {
                self.catalog.config.theme.gradient_start_hex =
                    horizon_client::ui_theme::format_hex_color(rgb);
                self.catalog.config.theme.preset = horizon_client::ui_theme::ThemePreset::Custom;
                self.catalog.config.theme.background_mode =
                    horizon_client::ui_theme::BackgroundMode::Gradient;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::SelectGradEndSwatch(rgb)) => {
                self.catalog.config.theme.gradient_end_hex =
                    horizon_client::ui_theme::format_hex_color(rgb);
                self.catalog.config.theme.preset = horizon_client::ui_theme::ThemePreset::Custom;
                self.catalog.config.theme.background_mode =
                    horizon_client::ui_theme::BackgroundMode::Gradient;
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
            }
            Some(Action::ResetTheme) => {
                self.catalog.config.theme =
                    horizon_client::ui_theme::LauncherThemeConfig::default();
                horizon_client::ui_theme::set_active_theme(self.catalog.config.theme.resolve());
                self.anim.trigger_theme_pulse();
                self.catalog.config.save(&self.home)?;
                self.catalog.status = "Theme reset to Nex default (Feather Mint).".into();
            }
            Some(Action::SkipIntro) => {
                self.anim.intro_done = true;
            }
            Some(Action::SetInstalledSubTab(tab)) => {
                self.catalog.installed_sub_tab = tab;
                self.catalog.editing = None;
                crate::platform::hide();
                self.catalog.scroll = 0.0;
                if tab == crate::catalog::InstalledSubTab::FileManager {
                    self.catalog.refresh_fm(&self.home);
                }
                self.transition();
            }
            Some(Action::SetInstalledFilter(filter)) => {
                self.catalog.installed_filter = filter;
                self.catalog.scroll = 0.0;
                self.transition();
            }
            Some(Action::CycleInstalledSort) => {
                self.catalog.installed_sort = self.catalog.installed_sort.next();
                self.catalog.sort_local_items();
                self.catalog.scroll = 0.0;
                self.press_rect = None;
                self.press_action = None;
            }
            Some(Action::ExportLocal(idx)) => {
                if let Some(item) = self.catalog.local.get(idx).cloned() {
                    let game_home = self.catalog.config.game_home(&self.home);
                    crate::document_store::sync_mods_folder(&game_home);
                    let path = if let Some(bid) = item.file.strip_prefix("builtin:") {
                        game_home.join("horizon-mods").join(format!("{bid}.mod.json"))
                    } else {
                        let direct = game_home.join(&item.file);
                        if direct.exists() {
                            direct
                        } else {
                            game_home.join(item.kind.folder()).join(&item.file)
                        }
                    };
                    if path.is_dir() {
                        match crate::documents::export_folder_prepared(
                            &self.home,
                            self.catalog.config.profile,
                            &path,
                        ) {
                            Ok((zip_path, _, msg)) => {
                                self.catalog.fm_clipboard = Some((vec![zip_path], false));
                                self.catalog.status = msg;
                            }
                            Err(e) => self.catalog.status = e,
                        }
                    } else {
                        self.catalog.fm_clipboard = Some((vec![path.clone()], false));
                        self.catalog.status = match crate::documents::export_file(
                            &self.home,
                            self.catalog.config.profile,
                            &path,
                        ) {
                            Ok(msg) => msg,
                            Err(e) => e,
                        };
                    }
                }
            }
            Some(Action::FmNavigateRoot(rel)) => {
                self.catalog.fm_navigate(&self.home, (*rel).to_owned());
                self.transition();
            }
            Some(Action::FmBreadcrumb(depth)) => {
                if depth == 0 {
                    self.catalog.fm_navigate(&self.home, String::new());
                } else {
                    let target = self
                        .catalog
                        .fm_current_dir
                        .split('/')
                        .filter(|s| !s.is_empty())
                        .take(depth)
                        .collect::<Vec<_>>()
                        .join("/");
                    self.catalog.fm_navigate(&self.home, target);
                }
            }
            Some(Action::FmBack) => {
                let _ = self.catalog.fm_back(&self.home);
            }
            Some(Action::FmForward) => {
                let _ = self.catalog.fm_forward(&self.home);
            }
            Some(Action::FmUp) => {
                self.catalog.fm_up(&self.home);
            }
            Some(Action::FmOpenEntry(idx)) => {
                if let Some(entry) = self.catalog.fm_entries.get(idx).cloned() {
                    if entry.is_dir {
                        self.catalog.fm_navigate(&self.home, entry.rel_path);
                    } else {
                        let game_home = self.catalog.config.game_home(&self.home);
                        match crate::document_store::fm_details(
                            &self.home,
                            &game_home,
                            &entry.rel_path,
                        ) {
                            Ok(details) => {
                                self.catalog.fm_modal =
                                    Some(crate::catalog::FmModal::Details(details));
                            }
                            Err(e) => self.catalog.status = e,
                        }
                    }
                }
            }
            Some(Action::FmToggleSelect(idx)) => {
                if let Some(entry) = self.catalog.fm_entries.get(idx) {
                    let rel = entry.rel_path.clone();
                    if !self.catalog.fm_selected.remove(&rel) {
                        self.catalog.fm_selected.insert(rel);
                    }
                }
            }
            Some(Action::FmSelectAll) => {
                for entry in &self.catalog.fm_entries {
                    self.catalog.fm_selected.insert(entry.rel_path.clone());
                }
            }
            Some(Action::FmClearSelection) => {
                self.catalog.fm_selected.clear();
            }
            Some(Action::FmCopy) => {
                self.catalog.fm_copy_or_cut(&self.home, false);
            }
            Some(Action::FmCut) => {
                self.catalog.fm_copy_or_cut(&self.home, true);
            }
            Some(Action::FmPaste) => {
                self.catalog.fm_paste_here(&self.home);
            }
            Some(Action::FmImportHere) => {
                let game_home = self.catalog.config.game_home(&self.home);
                match crate::document_store::resolve_fm_path(
                    &self.home,
                    &game_home,
                    &self.catalog.fm_current_dir,
                ) {
                    Ok(target_dir) => {
                        if let Err(e) = crate::documents::begin_into_dir(target_dir) {
                            self.catalog.status = e;
                        }
                    }
                    Err(e) => self.catalog.status = e,
                }
            }
            Some(Action::FmImportFolderHere) => {
                let game_home = self.catalog.config.game_home(&self.home);
                match crate::document_store::resolve_fm_path(
                    &self.home,
                    &game_home,
                    &self.catalog.fm_current_dir,
                ) {
                    Ok(target_dir) => {
                        if let Err(e) = crate::documents::begin_folder_into_dir(target_dir) {
                            self.catalog.status = e;
                        }
                    }
                    Err(e) => self.catalog.status = e,
                }
            }
            Some(Action::FmOpenNewFolder) => {
                self.catalog.fm_input_text = "New Folder".into();
                self.catalog.fm_modal = Some(crate::catalog::FmModal::NewFolder);
                self.catalog.editing = Some("fm_new_folder");
                crate::platform::show(&self.catalog.fm_input_text);
            }
            Some(Action::FmSubmitNewFolder) => {
                self.catalog.fm_submit_new_folder(&self.home);
            }
            Some(Action::FmOpenRename(idx)) => {
                if let Some(entry) = self.catalog.fm_entries.get(idx).cloned() {
                    if crate::document_store::is_protected_root_folder(&entry.rel_path) {
                        self.catalog.status =
                            "Built-in profile root folders cannot be renamed.".into();
                    } else {
                        self.catalog.fm_input_text = entry.name;
                        self.catalog.fm_modal = Some(crate::catalog::FmModal::Rename {
                            target_rel: entry.rel_path,
                        });
                        self.catalog.editing = Some("fm_rename");
                        crate::platform::show(&self.catalog.fm_input_text);
                    }
                }
            }
            Some(Action::FmOpenRenameSelected) => {
                if let Some(rel) = self.catalog.fm_selected.iter().next().cloned() {
                    if crate::document_store::is_protected_root_folder(&rel) {
                        self.catalog.status =
                            "Built-in profile root folders cannot be renamed.".into();
                    } else {
                        let cur_name = rel.rsplit_once('/').map_or(rel.as_str(), |(_, n)| n);
                        self.catalog.fm_input_text = cur_name.to_owned();
                        self.catalog.fm_modal =
                            Some(crate::catalog::FmModal::Rename { target_rel: rel });
                        self.catalog.editing = Some("fm_rename");
                        crate::platform::show(&self.catalog.fm_input_text);
                    }
                } else {
                    self.catalog.status = "Select a single file or folder to rename.".into();
                }
            }
            Some(Action::FmSubmitRename) => {
                self.catalog.fm_submit_rename(&self.home);
            }
            Some(Action::FmRequestDeleteSingle(idx)) => {
                if let Some(entry) = self.catalog.fm_entries.get(idx).cloned() {
                    if crate::document_store::is_protected_root_folder(&entry.rel_path) {
                        self.catalog.status =
                            "Built-in profile root folders cannot be deleted.".into();
                    } else {
                        self.catalog.fm_modal = Some(crate::catalog::FmModal::ConfirmDelete {
                            paths: vec![entry.rel_path],
                        });
                    }
                }
            }
            Some(Action::FmRequestDeleteSelected) => {
                if self.catalog.fm_selected.is_empty() {
                    self.catalog.status = "Select one or more items to delete.".into();
                } else {
                    let paths: Vec<String> = self
                        .catalog
                        .fm_selected
                        .iter()
                        .filter(|p| !crate::document_store::is_protected_root_folder(p))
                        .cloned()
                        .collect();
                    if paths.is_empty() {
                        self.catalog.status =
                            "Built-in profile root folders cannot be deleted.".into();
                    } else {
                        self.catalog.fm_modal =
                            Some(crate::catalog::FmModal::ConfirmDelete { paths });
                    }
                }
            }
            Some(Action::FmConfirmDelete) => {
                self.catalog.fm_confirm_delete(&self.home);
            }
            Some(Action::FmOpenDetails(idx)) => {
                if let Some(entry) = self.catalog.fm_entries.get(idx).cloned() {
                    let game_home = self.catalog.config.game_home(&self.home);
                    match crate::document_store::fm_details(&self.home, &game_home, &entry.rel_path)
                    {
                        Ok(details) => {
                            self.catalog.fm_modal = Some(crate::catalog::FmModal::Details(details));
                        }
                        Err(e) => self.catalog.status = e,
                    }
                }
            }
            Some(Action::FmExportSingle(idx)) => {
                self.catalog.fm_modal = None;
                if let Some(entry) = self.catalog.fm_entries.get(idx).cloned() {
                    let game_home = self.catalog.config.game_home(&self.home);
                    match crate::document_store::resolve_fm_path(
                        &self.home,
                        &game_home,
                        &entry.rel_path,
                    ) {
                        Ok(path) => {
                            if path.is_dir() {
                                match crate::documents::export_folder_prepared(
                                    &self.home,
                                    self.catalog.config.profile,
                                    &path,
                                ) {
                                    Ok((zip_path, _, msg)) => {
                                        self.catalog.fm_clipboard = Some((vec![zip_path], false));
                                        self.catalog.status = msg;
                                    }
                                    Err(e) => self.catalog.status = e,
                                }
                            } else {
                                self.catalog.fm_clipboard = Some((vec![path.clone()], false));
                                self.catalog.status = match crate::documents::export_file(
                                    &self.home,
                                    self.catalog.config.profile,
                                    &path,
                                ) {
                                    Ok(msg) => msg,
                                    Err(e) => e,
                                };
                            }
                        }
                        Err(e) => self.catalog.status = e,
                    }
                }
            }
            Some(Action::FmExportSelected) => {
                let target_rel = self.catalog.fm_selected.iter().next().cloned().or_else(|| {
                    (!self.catalog.fm_current_dir.is_empty())
                        .then(|| self.catalog.fm_current_dir.clone())
                });
                if let Some(rel) = target_rel {
                    let game_home = self.catalog.config.game_home(&self.home);
                    match crate::document_store::resolve_fm_path(&self.home, &game_home, &rel) {
                        Ok(path) => {
                            if path.is_dir() {
                                match crate::documents::export_folder_prepared(
                                    &self.home,
                                    self.catalog.config.profile,
                                    &path,
                                ) {
                                    Ok((zip_path, _, msg)) => {
                                        self.catalog.fm_clipboard = Some((vec![zip_path], false));
                                        self.catalog.status = msg;
                                    }
                                    Err(e) => self.catalog.status = e,
                                }
                            } else {
                                self.catalog.fm_clipboard = Some((vec![path.clone()], false));
                                self.catalog.status = match crate::documents::export_file(
                                    &self.home,
                                    self.catalog.config.profile,
                                    &path,
                                ) {
                                    Ok(msg) => msg,
                                    Err(e) => e,
                                };
                            }
                        }
                        Err(e) => self.catalog.status = e,
                    }
                } else {
                    self.catalog.status = "Select a file or folder (or tap Export on any row) to export.".into();
                }
            }
            Some(Action::OpenUpdateScreen) => {
                self.catalog.update_ui_open = true;
                self.catalog.update_anim_time = 0.0;
            }
            Some(Action::CloseUpdateScreen) => {
                self.catalog.update_ui_open = false;
                crate::updater::dismiss();
            }
            Some(Action::TriggerUpdateInstall) => {
                let status = crate::updater::get_status();
                match status {
                    crate::updater::UpdateStatus::Available(info) => {
                        crate::updater::download_and_install_in_background(info, self.home.clone());
                    }
                    crate::updater::UpdateStatus::Downloaded { path, .. } => {
                        crate::updater::trigger_install(&path);
                    }
                    crate::updater::UpdateStatus::Error(_) => {
                        if let Some(info) = self.catalog.update_info.clone() {
                            crate::updater::download_and_install_in_background(
                                info,
                                self.home.clone(),
                            );
                        }
                    }
                    _ => {}
                }
            }
            Some(Action::CheckForUpdates) => {
                self.catalog.status = "Checking for updates...".into();
                crate::updater::check_in_background();
            }
            Some(Action::FmCloseModal) => {
                self.catalog.fm_modal = None;
                self.catalog.editing = None;
                crate::platform::hide();
            }
            None => {}
        }
        // A tap that navigated must not leave its press outline on the new page,
        // including a move between settings categories inside the same page.
        if self.catalog.page != page_before || self.catalog.settings_category != category_before {
            self.press_rect = None;
            self.press_action = None;
        }
        Ok(())
    }

    /// Move to new content. The transition plays and any press highlight from the
    /// tap that caused it is dropped, so it never fades over the new content.
    pub(super) fn transition(&mut self) {
        self.press_rect = None;
        self.press_action = None;
        self.anim.trigger_page_transition();
    }

    fn toggle_bundled_mod(&mut self, id: &'static str) -> Result<()> {
        let game = self.catalog.config.game_home(&self.home);
        let mut list = horizon_client::mod_list::ModList::load(&game);
        let enabled = list.enabled.contains(id) && !list.disabled.contains(id);
        if enabled {
            list.enabled.remove(id);
            list.disabled.insert(id.into());
        } else {
            list.disabled.remove(id);
            list.enabled.insert(id.into());
        }
        std::fs::create_dir_all(&game)?;
        std::fs::write(game.join(horizon_client::mod_list::FILE), list.serialize())?;
        self.catalog.refresh(&self.home);
        self.catalog.status = format!(
            "Bundled {id} {}. Applies on Play; settings are in Options > Mods.",
            if enabled {
                "disabled"
            } else {
                "installed & enabled"
            }
        );
        Ok(())
    }

    fn modify_game_settings(&mut self, f: impl FnOnce(&mut horizon_client::settings::Settings)) {
        let game_home = self.catalog.config.game_home(&self.home);
        let _ = std::fs::create_dir_all(&game_home);
        let path = game_home.join("options.txt");
        let mut s = horizon_client::settings::Settings::load(&path);
        f(&mut s);
        s.save(&path);
    }

    fn modify_touch_settings(&mut self, f: impl FnOnce(&mut horizon_client::touch::Settings)) {
        let game_home = self.catalog.config.game_home(&self.home);
        let _ = std::fs::create_dir_all(&game_home);
        let mut t =
            horizon_client::touch::Settings::load_from(&game_home.join("horizon-touch.json"));
        f(&mut t);
        if !t.is_default_preset() {
            let _ = t.save_replace_preset(&game_home);
        } else {
            let _ = t.save_to(&game_home.join("horizon-touch.json"));
        }
    }

    fn apply_slider_fraction(&mut self, action: Action, frac: f32) {
        let t = frac.clamp(0.0, 1.0);
        match action {
            Action::RenderScaleDelta(_) => {
                let next_pct = (25.0 + t * 75.0).round() as u32;
                let scale = crate::display::RenderScale::new(next_pct);
                self.catalog.config.render_scale = scale;
                let _ = self.catalog.config.save(&self.home);
                crate::display::set_scale(scale);
                self.modify_game_settings(|s| {
                    s.horizon.resolution_scale = next_pct;
                });
                self.modify_touch_settings(|ts| {
                    ts.resolution_scale_percent = next_pct;
                });
            }
            Action::RenderDistDelta(_) => {
                let rd = (2.0 + t * 30.0).round() as i32;
                self.modify_game_settings(|s| s.render_distance = rd.clamp(2, 32));
            }
            Action::SimDistDelta(_) => {
                let sd = (5.0 + t * 27.0).round() as i32;
                self.modify_game_settings(|s| s.simulation_distance = sd.clamp(5, 32));
            }
            Action::FovDelta(_) => {
                let fov = (30.0 + t * 80.0).round();
                self.modify_game_settings(|s| s.fov = fov.clamp(30.0, 110.0));
            }
            Action::TouchSensDelta(_) => {
                let v = ((0.10 + t * 2.90) * 100.0).round() / 100.0;
                self.modify_touch_settings(|ts| ts.sensitivity = v.clamp(0.10, 3.0));
            }
            Action::MouseSensDelta(_) => {
                let v = ((0.05 + t * 0.95) * 100.0).round() / 100.0;
                self.modify_game_settings(|s| s.sensitivity = v.clamp(0.05, 1.0));
            }
            Action::ButtonScaleDelta(_) => {
                let v = ((0.60 + t * 1.00) * 100.0).round() / 100.0;
                self.modify_touch_settings(|ts| ts.button_scale = v.clamp(0.60, 1.60));
            }
            Action::PointerSizeDelta(_) => {
                let v = ((0.50 + t * 1.50) * 100.0).round() / 100.0;
                self.modify_touch_settings(|ts| {
                    ts.virtual_mouse_pointer_scale = v.clamp(0.50, 2.0)
                });
            }
            Action::UiScale => {
                let pct = (((85.0 + t * 45.0) / 5.0).round() * 5.0) as u32;
                // Live on every move, but written to disk only when the step
                // actually changes, so a drag does not hammer the settings file.
                if pct != self.catalog.config.ui_scale_percent {
                    self.catalog.config.ui_scale_percent = pct;
                    horizon_client::ui_theme::set_ui_scale_percent(pct);
                    let _ = self.catalog.config.save(&self.home);
                }
            }
            Action::GyroSensDelta(_) => {
                let v = ((0.10 + t * 2.90) * 100.0).round() / 100.0;
                self.modify_touch_settings(|ts| ts.gyro_sensitivity = v.clamp(0.10, 3.0));
            }
            _ => {}
        }
    }

    pub(super) fn ui_density(&self) -> f32 {
        let (Some(r), Some(gui)) = (&self.renderer, &self.gui) else {
            return 1.0;
        };
        let mut batch = HudBatch::new([r.config.width, r.config.height]);
        Ui::mobile(&gui.atlas, &mut batch, (0.0, 0.0)).density
    }

    /// The scroll limit of the list whose band holds `(x, y)` dp, when a touch
    /// that starts there belongs to that list. A list that spans the screen only
    /// has to hold the y; the Play screen's server list is one column of two, so
    /// a drag that starts on the cards beside it must leave the list alone.
    fn in_list_band(&self, x: f32, y: f32) -> Option<f32> {
        let [top, bottom, maximum] = self.list_view?;
        if y < top || y > bottom {
            return None;
        }
        if let Some([left, right]) = self.list_view_x
            && (x < left || x > right)
        {
            return None;
        }
        Some(maximum)
    }

    pub(super) fn touch_event(&mut self, events: &ActiveEventLoop, t: Touch) -> Result<()> {
        if self.catalog.page == Page::Skins
            && !self.login.visible
            && self.wardrobe.gesture(&t, self.ui_density())
        {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return Ok(());
        }
        self.focus = None;
        self.pending_focus = None;
        self.touch_pointer = true;
        self.key_nav = false;
        // A touch supersedes any mouse press the platform synthesised from it,
        // which would otherwise stay down for the rest of the session.
        self.mouse_down = false;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        self.cursor = (t.location.x, t.location.y);

        // Route all touches in the MCPE + GoyControl Editor through touch_hud_editor
        // and persist changes directly to the active profile's game_home.
        if self.control_editor.is_some() {
            let (rw, rh) = self.renderer.as_ref().map_or((1920, 1080), |r| {
                (r.config.width.max(1), r.config.height.max(1))
            });
            let game_home = self.catalog.config.game_home(&self.home);
            let prev_cwd = std::env::current_dir().ok();
            let _ = std::env::set_current_dir(&game_home);
            if let (Some(tc), Some(gui)) = (&mut self.control_editor, &self.gui) {
                tc.viewport(rw, rh);
                let mut b = HudBatch::new([rw, rh]);
                let norm = [
                    (t.location.x as f32 / rw as f32).clamp(0.0, 1.0),
                    (t.location.y as f32 / rh as f32).clamp(0.0, 1.0),
                ];
                let ended = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
                let closed = horizon_client::touch_ui::touch_hud_editor(
                    tc,
                    &mut b,
                    &gui.atlas,
                    t.id,
                    norm,
                    t.phase == TouchPhase::Started,
                    ended,
                );
                if let Some(ed) = &mut tc.editor
                    && std::mem::take(&mut ed.keyboard_request)
                {
                    let text = if ed.editing_save_desc {
                        ed.save_desc_input.clone()
                    } else {
                        ed.save_name_input.clone()
                    };
                    crate::platform::show(&text);
                }
                if ended || closed {
                    let _ = tc.settings.save_to(&game_home.join("horizon-touch.json"));
                }
                if closed || tc.editor.is_none() {
                    self.catalog.status = format!(
                        "Saved {} preset '{}' (controls/{}/{}.json).",
                        tc.settings.control_style.label(),
                        tc.settings.preset_name,
                        tc.settings.control_style.storage_subdir(),
                        tc.settings.preset_id
                    );
                    self.control_editor = None;
                }
            }
            if let Some(prev) = prev_cwd {
                let _ = std::env::set_current_dir(prev);
            }
            return Ok(());
        }

        let density = self.ui_density();
        let px = t.location.x as f32 / density;
        let py = t.location.y as f32 / density;
        match t.phase {
            TouchPhase::Started => {
                self.touch_down = true;
                // Remember what the finger landed on, so the control can show it.
                let landed = self
                    .targets
                    .iter()
                    .rev()
                    .find(|([x, y, w, h], _)| {
                        (*x..*x + *w).contains(&px) && (*y..*y + *h).contains(&py)
                    })
                    .map(|(rect, action)| (*rect, *action));
                self.press_rect = landed.map(|(rect, _)| rect);
                self.press_action = landed.map(|(_, action)| action);
                let hit_slider = SLIDER_TRACK_TARGETS.with(|list| {
                    list.borrow()
                        .iter()
                        .rev()
                        .find(|([x, y, w, h], _, _, _)| {
                            (*x..*x + *w).contains(&px) && (*y..*y + *h).contains(&py)
                        })
                        .map(|(_, action, bar_x, bar_w)| (*action, *bar_x, *bar_w))
                });
                if let Some((action, bar_x, bar_w)) = hit_slider {
                    ACTIVE_SLIDER_DRAG.with(|c| c.set(Some((action, bar_x, bar_w))));
                    self.drag = None;
                    // Hold the density this bar was drawn at for the whole drag:
                    // the GUI-scale slider resizes the UI, and measuring the
                    // finger against the new density would make it run away.
                    self.slider_density = density;
                    self.slider_px = Some([bar_x * density, bar_w * density]);
                    let frac = ((px - bar_x) / bar_w.max(1.0)).clamp(0.0, 1.0);
                    self.apply_slider_fraction(action, frac);
                } else {
                    ACTIVE_SLIDER_DRAG.with(|c| c.set(None));
                    self.fling = None;
                    self.velocity.stop();
                    self.drag = Some(super::gesture::Drag::new(t.location.x, t.location.y));
                }
            }
            TouchPhase::Moved => {
                if let Some((action, bar_x, bar_w)) = ACTIVE_SLIDER_DRAG.with(|c| c.get()) {
                    let px = t.location.x as f32 / self.slider_density.max(0.001);
                    let frac = ((px - bar_x) / bar_w.max(1.0)).clamp(0.0, 1.0);
                    self.apply_slider_fraction(action, frac);
                } else {
                    let density_f64 = density as f64;
                    let mut delta = 0.0;
                    let mut moved = false;
                    let mut origin = (0.0, 0.0);
                    if let Some(drag) = &mut self.drag {
                        delta = drag.update(t.location.x, t.location.y, density_f64);
                        moved = drag.moved;
                        origin = (
                            (drag.origin_x() / density_f64) as f32,
                            (drag.origin_y() / density_f64) as f32,
                        );
                    }
                    if moved {
                        self.press_rect = None;
                        self.velocity.sample(delta);
                        if let Some(chooser) = &mut self.chooser {
                            chooser.scroll = (chooser.scroll + delta).max(0.0);
                        } else if let Some(modal) = &mut self.catalog.project_modal {
                            modal.scroll = (modal.scroll + delta).max(0.0);
                        } else if let Some(maximum) = self.in_list_band(origin.0, origin.1) {
                            self.catalog.scroll = (self.catalog.scroll + delta).clamp(0.0, maximum);
                        }
                    }
                }
            }
            TouchPhase::Ended => {
                // The wash and outline fade out with press_anim and are dropped
                // once it reaches zero, so a release is smooth, not a snap.
                self.touch_down = false;
                self.slider_px = None;
                if ACTIVE_SLIDER_DRAG.with(|c| c.take()).is_some() {
                    self.drag = None;
                } else if let Some(drag) = self.drag.take() {
                    if !drag.moved {
                        self.activate(events)?;
                    } else {
                        let density = density as f64;
                        let origin = (
                            (drag.origin_x() / density) as f32,
                            (drag.origin_y() / density) as f32,
                        );
                        if self.in_list_band(origin.0, origin.1).is_some() {
                            self.fling = super::gesture::Fling::new(self.velocity.speed());
                        }
                    }
                }
                self.velocity.stop();
            }
            TouchPhase::Cancelled => {
                self.touch_down = false;
                self.slider_px = None;
                ACTIVE_SLIDER_DRAG.with(|c| c.set(None));
                self.drag = None;
                self.press_rect = None;
            }
        }
        Ok(())
    }
    pub(super) fn type_key(&mut self, key: KeyEvent) {
        if key.physical_key == PhysicalKey::Code(KeyCode::Escape)
            || key.logical_key
                == winit::keyboard::Key::Named(winit::keyboard::NamedKey::BrowserBack)
        {
            if !key.repeat {
                self.request_back();
            }
            return;
        }
        let editor_typing = self
            .control_editor
            .as_ref()
            .and_then(|tc| tc.editor.as_ref())
            .is_some_and(|ed| ed.save_dialog_open);
        if self.catalog.editing.is_none() && !editor_typing {
            return;
        }
        let out = match key.physical_key {
            PhysicalKey::Code(KeyCode::Backspace) => Some(Output::Backspace),
            PhysicalKey::Code(KeyCode::Enter) => {
                crate::platform::hide();
                Some(Output::Enter)
            }
            _ => key.text.map(|s| Output::Text(s.into())),
        };
        if let Some(out) = out {
            self.edit_text(out);
        }
    }

    /// The Play screen in the mockup's shape: a version row, the big Launch
    /// button, a server search and the Indian server list down the left, and
    /// the shader and mods cards down the right. A narrow screen stacks the
    /// columns instead of squeezing them, and drops the cards when there is no
    /// room for both them and the list.
    #[allow(clippy::too_many_arguments)]
    fn draw_play_feather(
        &mut self,
        ui: &mut Ui,
        content_x: f32,
        content_w: f32,
        h: f32,
        top_y: f32,
        installed: bool,
        compact: bool,
    ) {
        let gap = if compact { 10.0 } else { 16.0 };
        let two_cols = content_w >= 560.0;
        let left_w = if two_cols {
            ((content_w - gap) * 0.55).floor()
        } else {
            content_w
        };
        let right_x = content_x + left_w + gap;
        let right_w = content_w - left_w - gap;
        // The cards need room of their own; on a short phone screen the list
        // matters more, so they wait for a taller window.
        let cards_h = if two_cols {
            0.0
        } else if h >= 620.0 {
            196.0
        } else {
            0.0
        };
        let list_bottom = h - 14.0 - cards_h;

        let mut y = top_y;
        let version_h = 46.0;
        self.feather_version_row(ui, [content_x, y, left_w, version_h]);
        y += version_h + 8.0;

        let launch_h = 56.0;
        self.feather_launch(ui, [content_x, y, left_w, launch_h], installed);
        y += launch_h + 8.0;

        let search_h = 46.0;
        self.feather_search(ui, [content_x, y, left_w, search_h]);
        y += search_h + gap;

        self.feather_servers(ui, content_x, y, left_w, (list_bottom - y).max(90.0));

        if two_cols {
            self.feather_cards(ui, right_x, top_y, right_w, (list_bottom - top_y).max(140.0));
        } else if cards_h > 0.0 {
            self.feather_cards(ui, content_x, list_bottom + gap, content_w, cards_h);
        }
    }

    /// The version row: the game version this build launches, and the profile
    /// it launches it in. Tapping it opens the profile chooser, which is where
    /// a second profile is picked.
    fn feather_version_row(&mut self, ui: &mut Ui, rect: [f32; 4]) {
        let [x, y, w, h] = rect;
        ui.rounded(x, y, w, h, 10.0, nex_card());
        ui.stroke_rounded(x, y, w, h, 10.0, 1.5, nex_border());
        let version = format!("Minecraft {}", horizon_core::VANILLA_VERSION);
        ui.text_clipped(
            Face::Medium,
            13.5,
            x + 14.0,
            y + (h - 19.0) * 0.5,
            (w - 130.0).max(60.0),
            my3_text(),
            &version,
        );
        ui.icon(
            Icon::ChevronDown,
            x + w - 26.0,
            y + (h - 12.0) * 0.5,
            12.0,
            my3_muted(),
        );
        if w > 240.0 {
            let profile = format!("Profile {}", self.catalog.config.profile + 1);
            let profile_w = ui.measure(Face::Regular, 11.5, &profile);
            ui.text(
                Face::Regular,
                11.5,
                x + w - 38.0 - profile_w,
                y + (h - 16.0) * 0.5,
                my3_muted(),
                &profile,
            );
        }
        self.targets.push(([x, y, w, h], Action::Profile));
    }

    /// The Launch button: one wide accent bar with the play mark and the
    /// label that matches the state (download, launch, launching).
    fn feather_launch(&mut self, ui: &mut Ui, rect: [f32; 4], installed: bool) {
        let [x, y, w, h] = rect;
        let launching = self.launching || self.session_worker.is_some();
        let label = if launching {
            "Launching..."
        } else if installed {
            "Launch Nex"
        } else if self.error.is_some() {
            "Retry download"
        } else {
            "Download Minecraft 26.3"
        };
        ui.rounded(x, y, w, h, 12.0, nex_primary());
        if launching {
            ui.m3_wavy_circular_spinner(x + 26.0, y + h * 0.5, 8.0, self.anim.shimmer_phase);
        } else {
            ui.icon(
                Icon::Play,
                x + 20.0,
                y + (h - 16.0) * 0.5,
                16.0,
                my3_on_accent(),
            );
        }
        let size = 15.0;
        let label_w = ui.measure(Face::SemiBold, size, label);
        // Centred in the button, nudged right by half the mark so the label and
        // the mark read as one block.
        let tx = x + ((w - label_w) * 0.5 + 10.0).max(44.0);
        ui.text(
            Face::SemiBold,
            size,
            tx,
            y + (h - 21.0) * 0.5,
            my3_on_accent(),
            label,
        );
        self.targets.push(([x, y, w, h], Action::Play));
    }

    /// The server search box: a magnifier, the query, and a caret while it has
    /// the keyboard. Typing goes through the same field machinery as the other
    /// text boxes (`Action::Field` and `Catalog::edit`).
    fn feather_search(&mut self, ui: &mut Ui, rect: [f32; 4]) {
        let [x, y, w, h] = rect;
        let active = self.catalog.editing == Some("server_search");
        ui.rounded(x, y, w, h, 10.0, nex_card());
        ui.stroke_rounded(
            x,
            y,
            w,
            h,
            10.0,
            if active { 2.0 } else { 1.5 },
            if active { nex_primary() } else { nex_border() },
        );
        ui.icon(
            Icon::Search,
            x + 13.0,
            y + (h - 15.0) * 0.5,
            15.0,
            my3_muted(),
        );
        let text_x = x + 38.0;
        let text_w = (w - 52.0).max(24.0);
        let query = self.catalog.server_query.clone();
        let baseline = y + (h - 18.0) * 0.5;
        if query.is_empty() {
            let hint = ui.fit_text(
                Face::Regular,
                12.5,
                "Search Indian servers or paste an IP",
                text_w,
            );
            ui.text(Face::Regular, 12.5, text_x, baseline, my3_muted(), &hint);
        } else {
            let shown = tail_text(ui, Face::Regular, 12.5, &query, text_w);
            let drawn = ui.text(Face::Regular, 12.5, text_x, baseline, my3_text(), &shown);
            if active {
                ui.fill(
                    text_x + drawn + 1.5,
                    y + (h - 16.0) * 0.5,
                    1.5,
                    16.0,
                    nex_primary(),
                );
            }
        }
        self.targets
            .push(([x, y, w, h], Action::Field("server_search")));
    }

    /// "India", the count, the refresh, the rows, and the row that joins an
    /// address typed into the search box. The list is the one thing on this
    /// screen that scrolls: a drag inside it moves the rows, a fling keeps them
    /// going after the finger lifts, and the bar on its right says how far down
    /// the list you are.
    fn feather_servers(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) {
        self.servers.refresh();
        let query = self.catalog.server_query.clone();
        let typed = query.trim().to_owned();
        let rows: Vec<&'static server_browser::IndiaServer> = server_browser::INDIA
            .iter()
            .filter(|server| server_browser::matches(*server, &query))
            .collect();

        let header_h = 26.0;
        let title = "India";
        ui.text(Face::SemiBold, 15.0, x, y, my3_text(), title);
        let title_w = ui.measure(Face::SemiBold, 15.0, title);
        let count_label = if typed.is_empty() {
            format!("{} servers", rows.len())
        } else {
            format!("{} of {}", rows.len(), server_browser::INDIA.len())
        };
        ui.text(
            Face::Regular,
            11.0,
            x + title_w + 10.0,
            y + 4.0,
            my3_muted(),
            &count_label,
        );
        let refresh = [x + w - 60.0, y - 2.0, 60.0, 22.0];
        ui.text(
            Face::Medium,
            11.0,
            refresh[0] + 8.0,
            y + 1.0,
            nex_primary(),
            "Refresh",
        );
        self.targets.push((refresh, Action::ServerRefresh));

        let row_h = 54.0;
        let row_gap = 8.0;
        let list_top = y + header_h;
        let list_bottom = y + h;

        // An address in the search box is something to join, not to filter by;
        // it takes the first row of the list's band and the rows start below it.
        let join_row = server_browser::looks_like_address(&typed);
        let join_h = if join_row { row_h + row_gap } else { 0.0 };
        let rows_top = list_top + join_h;
        let visible_h = (list_bottom - rows_top).max(row_h);
        let row_step = row_h + row_gap;
        let total = rows.len() as f32 * row_step - row_gap;
        let max_scroll = (total - visible_h).max(0.0);

        // A fling from the last touch keeps the rows moving between frames and
        // comes to rest at either end of the list.
        if let Some(fling) = &mut self.fling {
            let running = fling.step(&mut self.catalog.scroll, max_scroll);
            if !running {
                self.fling = None;
            }
        }
        self.catalog.scroll = self.catalog.scroll.clamp(0.0, max_scroll);

        // The list claims this band for the launcher's touch drag, so a drag
        // that starts on the rows scrolls them, and one that starts on the
        // cards beside them leaves the list alone.
        if max_scroll > 0.0 {
            self.list_view = Some([rows_top, rows_top + visible_h, max_scroll]);
            self.list_view_x = Some([x, x + w]);
        } else {
            self.fling = None;
        }

        ui.set_clip(Some([x, rows_top, w, visible_h]));
        for (index, server) in rows.iter().enumerate() {
            let row_y = rows_top + index as f32 * row_step - self.catalog.scroll;
            if row_y + row_h < rows_top || row_y > rows_top + visible_h {
                continue;
            }
            let position = server_browser::INDIA
                .iter()
                .position(|s| s.address == server.address)
                .unwrap_or(index);
            self.feather_server_row(ui, [x, row_y, w, row_h], position, *server);
        }
        ui.set_clip(None);

        if join_row {
            let rect = [x, list_top, w, row_h];
            ui.rounded(rect[0], rect[1], rect[2], rect[3], 10.0, my3_accent_soft());
            ui.stroke_rounded(rect[0], rect[1], rect[2], rect[3], 10.0, 1.5, nex_primary());
            ui.icon(
                Icon::ArrowRight,
                x + 14.0,
                rect[1] + (row_h - 15.0) * 0.5,
                15.0,
                nex_primary(),
            );
            ui.text_clipped(
                Face::Medium,
                13.0,
                x + 40.0,
                rect[1] + 9.0,
                (w - 150.0).max(60.0),
                my3_text(),
                &format!("Join {typed}"),
            );
            ui.text_clipped(
                Face::Regular,
                11.0,
                x + 40.0,
                rect[1] + 27.0,
                (w - 150.0).max(60.0),
                my3_muted(),
                "Address from the search box",
            );
            let connect = [x + w - 98.0, rect[1] + (row_h - 30.0) * 0.5, 88.0, 30.0];
            ui.rounded(
                connect[0],
                connect[1],
                connect[2],
                connect[3],
                8.0,
                color::with_alpha(nex_primary(), 0.10),
            );
            ui.stroke_rounded(
                connect[0],
                connect[1],
                connect[2],
                connect[3],
                8.0,
                1.5,
                nex_primary(),
            );
            let label_w = ui.measure(Face::SemiBold, 12.0, "Connect");
            ui.text(
                Face::SemiBold,
                12.0,
                connect[0] + (connect[2] - label_w) * 0.5,
                connect[1] + 7.0,
                nex_primary(),
                "Connect",
            );
            self.targets.push((connect, Action::JoinTypedAddress));
        }

        if rows.is_empty() {
            ui.text(
                Face::Regular,
                12.0,
                x,
                rows_top + 4.0,
                my3_muted(),
                "No server matches that search.",
            );
        }
    }

    /// One server row: the badge tile, the name, the address, the player count
    /// the last ping reported, and Connect.
    fn feather_server_row(
        &mut self,
        ui: &mut Ui,
        rect: [f32; 4],
        index: usize,
        server: &'static server_browser::IndiaServer,
    ) {
        let [x, y, w, h] = rect;
        ui.rounded(x, y, w, h, 10.0, nex_card());
        ui.stroke_rounded(x, y, w, h, 10.0, 1.5, nex_border());
        let tile = 34.0;
        let tile_x = x + 10.0;
        let tile_y = y + (h - tile) * 0.5;
        ui.rounded(tile_x, tile_y, tile, tile, 9.0, my3_accent_soft());
        // The server's own 64x64 icon, once its ping has brought one: drawn
        // rounded into the same tile, over the badge it is replacing. Until
        // then (and for a server that sends no icon) the initials hold the row,
        // so nothing looks broken while the icons load.
        let icon = self.servers.icon(server.address);
        let mut drew_icon = false;
        if let Some(rgba) = &icon {
            drew_icon = ui.image(
                &format!("server-icon:{}", server.address),
                SERVER_ICON_SIZE,
                SERVER_ICON_SIZE,
                rgba,
                tile_x,
                tile_y,
                tile,
                tile,
            );
        }
        if !drew_icon {
            let badge_w = ui.measure(Face::SemiBold, 11.5, server.badge);
            ui.text(
                Face::SemiBold,
                11.5,
                tile_x + (tile - badge_w) * 0.5,
                y + (h - 16.0) * 0.5,
                nex_primary(),
                server.badge,
            );
        }

        let connect_w = 88.0;
        let connect = [x + w - connect_w - 10.0, y + (h - 30.0) * 0.5, connect_w, 30.0];
        let text_x = x + 54.0;
        let text_w = (connect[0] - text_x - 12.0).max(60.0);
        ui.text_clipped(
            Face::SemiBold,
            13.0,
            text_x,
            y + 9.0,
            text_w,
            my3_text(),
            server.name,
        );
        ui.text_clipped(
            Face::Regular,
            11.0,
            text_x,
            y + 27.0,
            text_w,
            nex_primary(),
            server.address,
        );

        // The count sits between the address and Connect when the row is wide
        // enough to hold it; on a narrow phone it would collide, so it waits.
        let status = self.servers.status(server.address);
        let players = status.players_label();
        let players_w = ui.measure(Face::Regular, 11.0, &players);
        if connect[0] - text_x > players_w + 40.0 {
            ui.text(
                Face::Regular,
                11.0,
                connect[0] - players_w - 14.0,
                y + (h - 16.0) * 0.5,
                if status == server_browser::Status::Offline {
                    my3_muted()
                } else {
                    my3_text()
                },
                &players,
            );
        }

        ui.rounded(
            connect[0],
            connect[1],
            connect[2],
            connect[3],
            8.0,
            color::with_alpha(nex_primary(), 0.10),
        );
        ui.stroke_rounded(
            connect[0],
            connect[1],
            connect[2],
            connect[3],
            8.0,
            1.5,
            nex_primary(),
        );
        let label_w = ui.measure(Face::SemiBold, 12.0, "Connect");
        ui.text(
            Face::SemiBold,
            12.0,
            connect[0] + (connect[2] - label_w) * 0.5,
            connect[1] + 7.0,
            nex_primary(),
            "Connect",
        );
        self.targets.push((connect, Action::ServerConnect(index)));
    }

    /// The right column: the shader card over the mods card. Both count what
    /// this install actually has, so the numbers are the real ones.
    fn feather_cards(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) {
        let shader_packs: Vec<(String, bool)> = self
            .catalog
            .local
            .iter()
            .filter(|item| item.kind == horizon_client::content_files::Kind::Shaders)
            .map(|item| (item.title.clone(), item.enabled))
            .collect();
        let mods_installed = self
            .catalog
            .local
            .iter()
            .filter(|item| item.kind == horizon_client::content_files::Kind::Mods)
            .count();
        let mods_ready = horizon_client::mod_list::ANDROID_BUNDLED.len() + mods_installed;

        let hero_h = (h * 0.62).clamp(120.0, 260.0);
        self.feather_shader_card(ui, x, y, w, hero_h, &shader_packs);
        if h > hero_h + 100.0 {
            let mods_y = y + hero_h + 12.0;
            self.feather_mods_card(ui, x, mods_y, w, (h - hero_h - 12.0).min(120.0), mods_ready);
        }
    }

    fn feather_shader_card(
        &mut self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        packs: &[(String, bool)],
    ) {
        ui.rounded(x, y, w, h, 12.0, nex_card());
        ui.stroke_rounded(x, y, w, h, 12.0, 1.5, nex_border());

        // The banner: a tonal green block, the pack's name across it in the
        // mockup's spaced capitals. The framework has no rounded-clipped
        // gradient, so this is one flat tonal fill rather than a gradient.
        let banner_h = (h * 0.56).clamp(72.0, 150.0);
        ui.rounded(x, y, w, banner_h, 12.0, my3_accent_soft());
        ui.fill(x + 1.5, y + banner_h - 2.0, w - 3.0, 1.5, nex_primary());

        let (name, installed) = match packs.first() {
            Some((title, enabled)) => (title.clone(), *enabled),
            None => ("Nex Shaders".to_owned(), false),
        };
        let title_size = if banner_h > 110.0 { 20.0 } else { 15.0 };
        let title = ui.fit_text(Face::SemiBold, title_size, &name, w - 32.0);
        let title_w = ui.measure(Face::SemiBold, title_size, &title);
        ui.text(
            Face::SemiBold,
            title_size,
            x + (w - title_w) * 0.5,
            y + banner_h * 0.32,
            my3_text(),
            &title,
        );
        let subtitle = if installed {
            "Shader pack · installed".to_owned()
        } else if packs.is_empty() {
            "Shader packs · none installed".to_owned()
        } else {
            format!("Shader packs · {} installed", packs.len())
        };
        let sub = ui.fit_text(Face::Medium, 11.0, &subtitle, w - 32.0);
        let sub_w = ui.measure(Face::Medium, 11.0, &sub);
        ui.text(
            Face::Medium,
            11.0,
            x + (w - sub_w) * 0.5,
            y + banner_h * 0.32 + title_size + 10.0,
            my3_muted(),
            &sub,
        );

        // The body: what the pack does, and the way to the shader page.
        let body_y = y + banner_h + 10.0;
        ui.text_clipped(
            Face::SemiBold,
            13.0,
            x + 14.0,
            body_y,
            w - 28.0,
            my3_text(),
            &name,
        );
        let copy = if packs.is_empty() {
            "Shader packs change how light, water and weather look in game. Install one here and it loads on the next launch."
        } else {
            "Installed and ready. Turn it on or off on the Shaders page; the game picks it up on the next launch."
        };
        let body_h = (h - banner_h - 56.0).max(0.0);
        if body_h > 14.0 {
            let lines = wrap_text_lines(ui, Face::Regular, 11.5, copy, w - 28.0);
            let fit = ((body_h / 16.0).floor() as usize).max(1);
            for (index, line) in lines.iter().take(fit).enumerate() {
                ui.text(
                    Face::Regular,
                    11.5,
                    x + 14.0,
                    body_y + 18.0 + index as f32 * 16.0,
                    my3_muted(),
                    line,
                );
            }
        }
        let button_h = 30.0;
        let button_y = y + h - button_h - 12.0;
        if button_y > body_y + 14.0 {
            // `clamp` panics when the floor is above the ceiling, so a card too
            // narrow for the label takes the widest button it can hold.
            let button_w = (ui.measure(Face::SemiBold, 12.0, "Browse shaders") + 30.0)
                .min((w - 28.0).max(72.0))
                .max(72.0);
            let rect = [x + 14.0, button_y, button_w, button_h];
            ui.rounded(rect[0], rect[1], rect[2], rect[3], 8.0, nex_primary());
            let label_w = ui.measure(Face::SemiBold, 12.0, "Browse shaders");
            ui.text(
                Face::SemiBold,
                12.0,
                rect[0] + (rect[2] - label_w) * 0.5,
                rect[1] + 7.0,
                my3_on_accent(),
                "Browse shaders",
            );
            self.targets.push((rect, Action::Page(Page::Shaders)));
        }
    }

    fn feather_mods_card(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, ready: usize) {
        ui.rounded(x, y, w, h, 12.0, nex_card());
        ui.stroke_rounded(x, y, w, h, 12.0, 1.5, nex_border());
        ui.text(
            Face::SemiBold,
            14.0,
            x + 14.0,
            y + 10.0,
            my3_text(),
            &format!("{ready} mods ready"),
        );
        let copy = "Zoom, minimap, recipes and more, built for Nex. Turn one on and it loads on the next launch.";
        let lines = wrap_text_lines(ui, Face::Regular, 11.5, copy, w - 28.0);
        let room = ((h - 66.0) / 16.0).floor().max(0.0) as usize;
        for (index, line) in lines.iter().take(room.max(1)).enumerate() {
            ui.text(
                Face::Regular,
                11.5,
                x + 14.0,
                y + 30.0 + index as f32 * 16.0,
                my3_muted(),
                line,
            );
        }
        let button_h = 28.0;
        let button_y = y + h - button_h - 10.0;
        if button_y > y + 28.0 {
            let button_w = (ui.measure(Face::SemiBold, 12.0, "Browse mods") + 28.0)
                .min((w - 28.0).max(72.0))
                .max(72.0);
            let rect = [x + 14.0, button_y, button_w, button_h];
            ui.rounded(rect[0], rect[1], rect[2], rect[3], 8.0, nex_primary());
            let label_w = ui.measure(Face::SemiBold, 12.0, "Browse mods");
            ui.text(
                Face::SemiBold,
                12.0,
                rect[0] + (rect[2] - label_w) * 0.5,
                rect[1] + 6.0,
                my3_on_accent(),
                "Browse mods",
            );
            self.targets.push((rect, Action::Page(Page::Mods)));
        }
    }
}

fn format_downloads(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The end of `text` that fits in `max_w`, so a search box keeps showing what
/// was just typed instead of the characters it started with.
fn tail_text(ui: &Ui, face: Face, size: f32, text: &str, max_w: f32) -> String {
    if ui.measure(face, size, text) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut start = chars.len();
    while start > 0 {
        let candidate: String = chars[start - 1..].iter().collect();
        if ui.measure(face, size, &candidate) > max_w {
            break;
        }
        start -= 1;
    }
    chars[start..].iter().collect()
}

fn wrap_text_lines(ui: &Ui, face: Face, size: f32, text: &str, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            if lines.last().is_some_and(|l: &String| !l.is_empty()) {
                lines.push(String::new());
            }
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if ui.measure(face, size, &candidate) <= max_w || current.is_empty() {
                current = candidate;
            } else {
                lines.push(current);
                current = word.to_owned();
            }
            if lines.len() >= 16 {
                break;
            }
        }
        if !current.is_empty() && lines.len() < 16 {
            lines.push(current);
        }
        if lines.len() >= 16 {
            break;
        }
    }
    if lines.is_empty() {
        lines.push("No additional description available.".into());
    }
    lines
}

/// Whether any `.gif` has already been imported for the Custom background.
fn custom_background_file_exists(home: &std::path::Path) -> bool {
    std::fs::read_dir(home.join("backgrounds"))
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
            })
        })
        .unwrap_or(false)
}

/// While the Custom background is selected, watches `<home>/backgrounds` (every ~1.5 s) for
/// the newest `.gif` and decodes it on a worker thread. Photos and videos are ignored.
fn custom_background_poll(home: &std::path::Path) {
    use std::sync::Mutex;
    use std::time::{Duration, Instant, SystemTime};
    static LAST_CHECK: Mutex<Option<Instant>> = Mutex::new(None);
    static LOADED: Mutex<Option<(std::path::PathBuf, SystemTime)>> = Mutex::new(None);
    static LOADING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !horizon_client::ui_theme::active_theme().is_custom || LOADING.load(Ordering::Relaxed) {
        return;
    }
    {
        let mut last = LAST_CHECK.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
            return;
        }
        *last = Some(Instant::now());
    }
    let mut newest: Option<(std::path::PathBuf, SystemTime)> = None;
    if let Ok(entries) = std::fs::read_dir(home.join("backgrounds")) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_gif = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("gif"));
            if !is_gif {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            if newest.as_ref().is_none_or(|(_, t)| modified > *t) {
                newest = Some((path, modified));
            }
        }
    }
    let Some(key) = newest else {
        return;
    };
    if LOADED.lock().unwrap_or_else(|e| e.into_inner()).as_ref() == Some(&key)
        && horizon_client::ui_theme::custom_background_loaded()
    {
        return;
    }
    LOADING.store(true, Ordering::Relaxed);
    std::thread::spawn(move || {
        let (path, _) = &key;
        match decode_custom_gif(path) {
            Ok(background) => {
                horizon_client::ui_theme::set_custom_background(Some(background));
                // Keep only the newest GIF on disk.
                if let Some(dir) = path.parent()
                    && let Ok(entries) = std::fs::read_dir(dir)
                {
                    for entry in entries.flatten() {
                        let other = entry.path();
                        let is_gif = other
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("gif"));
                        if is_gif && other != *path {
                            let _ = std::fs::remove_file(other);
                        }
                    }
                }
            }
            Err(error) => log::warn!("Custom background: {error}"),
        }
        *LOADED.lock().unwrap_or_else(|e| e.into_inner()) = Some(key);
        LOADING.store(false, Ordering::Relaxed);
    });
}

/// Decodes a GIF into at most 150 frames of an 80x45 colour grid (centre-cropped to 16:9,
/// colours reduced to 12 bits so neighbouring cells merge into long runs).
fn decode_custom_gif(
    path: &std::path::Path,
) -> std::result::Result<horizon_client::ui_theme::CustomBackground, String> {
    use image::{AnimationDecoder, imageops};
    const COLS: u32 = 80;
    const ROWS: u32 = 45;
    const MAX_FRAMES: usize = 48;
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > 40 * 1024 * 1024 {
        return Err("GIF is larger than 40 MB".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file))
        .map_err(|e| e.to_string())?;
    let mut frames: Vec<Vec<u32>> = Vec::new();
    let mut delays_ms: Vec<u32> = Vec::new();
    for frame in decoder.into_frames().take(MAX_FRAMES) {
        let frame = frame.map_err(|e| e.to_string())?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        let delay = (numer / denom.max(1)).clamp(20, 1000);
        let buffer = frame.into_buffer();
        let (sw, sh) = buffer.dimensions();
        if sw == 0 || sh == 0 {
            continue;
        }
        let (cw, ch) = if sw * ROWS > sh * COLS {
            ((sh * COLS / ROWS).max(1), sh)
        } else {
            (sw, (sw * ROWS / COLS).max(1))
        };
        let cropped =
            imageops::crop_imm(&buffer, (sw - cw) / 2, (sh - ch) / 2, cw, ch).to_image();
        let small = imageops::resize(&cropped, COLS, ROWS, imageops::FilterType::Triangle);
        let mut cells = Vec::with_capacity((COLS * ROWS) as usize);
        for pixel in small.pixels() {
            let [r, g, b, a] = pixel.0;
            if a < 128 {
                cells.push(0);
                continue;
            }
            let q = |v: u8| ((v >> 4) as u32) * 17;
            cells.push((q(r) << 16) | (q(g) << 8) | q(b));
        }
        frames.push(cells);
        delays_ms.push(delay);
    }
    if frames.is_empty() {
        return Err("GIF has no frames".into());
    }
    Ok(horizon_client::ui_theme::CustomBackground {
        cols: COLS,
        rows: ROWS,
        frames,
        delays_ms,
    })
}

// ===================== Nex start screen, quick menu and section screens =====================
//
// The seven screens the design fixes: the start screen, the account quick menu,
// Manage Account, Your Friends, the log-out confirmation, a news card and the
// compact settings page. Everything is drawn with the same primitives the rest
// of the launcher uses, in the active theme's colours.

/// The hero backdrop the start screen draws behind its launch card, decoded once.
static NEX_BACKDROP: std::sync::OnceLock<Option<(u32, u32, Vec<u8>)>> = std::sync::OnceLock::new();

fn nex_backdrop() -> Option<&'static (u32, u32, Vec<u8>)> {
    NEX_BACKDROP
        .get_or_init(|| {
        horizon_client::hud::decode_bytes(include_bytes!("../../assets/nex/hero.png")).ok()
    })
        .as_ref()
}

/// The actions that only exist to dismiss something when the user taps outside a
/// panel. A press on one of these must not be drawn as a pressed control.
fn is_dismissal(action: Action) -> bool {
    matches!(
        action,
        Action::CloseQuickMenu
            | Action::CloseSocialMenu
            | Action::CloseNotifications
            | Action::SkipIntro
    )
}

/// A one-way dark veil over `rect` so the hero's text stays readable over any
/// backdrop. `from`/`to` are 0..1 alphas. It is one quad with a colour at each
/// end, so the ramp is smooth: a stack of bands leaves a line at every seam.
fn nex_veil(ui: &mut Ui, rect: [f32; 4], from: f32, to: f32, horizontal: bool) {
    let [x, y, w, h] = rect;
    let shade = |a: f32| horizon_client::hud::rgba(4, 4, 8, (a.clamp(0.0, 1.0) * 255.0) as u8);
    // `horizontal` means the veil is darker at the left edge, so it runs across x.
    ui.fill_ramp(x, y, w, h, shade(from), shade(to), !horizontal);
}

/// A flat rounded button with centred text.
fn nex_button(
    ui: &mut Ui,
    targets: &mut Vec<([f32; 4], Action)>,
    rect: [f32; 4],
    label: &str,
    fill: u32,
    ink: u32,
    action: Action,
) {
    let [x, y, w, h] = rect;
    ui.rounded(x, y, w, h, 8.0, fill);
    ui.centered_fit(Face::Medium, 12.0, [x + 4.0, y + (h - 17.0) * 0.5, w - 8.0, 17.0], ink, label);
    targets.push((rect, action));
}

/// The small section label above a card's rows.
fn nex_section_label(ui: &mut Ui, x: f32, y: f32, label: &str) {
    ui.text(Face::Medium, 11.0, x, y, my3_muted(), label);
}

/// One label/value row, with the value right-aligned.
fn nex_row(ui: &mut Ui, x: f32, y: f32, w: f32, label: &str, value: &str, value_ink: u32) {
    ui.text_clipped(Face::Regular, 12.0, x, y, (w * 0.55).max(60.0), my3_muted(), label);
    let vw = ui.measure(Face::Medium, 12.0, value).min(w * 0.45);
    let fitted = ui.fit_text(Face::Medium, 12.0, value, vw);
    let tw = ui.measure(Face::Medium, 12.0, &fitted);
    ui.text(Face::Medium, 12.0, x + w - tw, y, value_ink, &fitted);
}

/// A small square icon button.
fn nex_icon_button(
    ui: &mut Ui,
    targets: &mut Vec<([f32; 4], Action)>,
    rect: [f32; 4],
    icon: Icon,
    fill: u32,
    ink: u32,
    action: Action,
) {
    let [x, y, w, h] = rect;
    ui.rounded(x, y, w, h, 8.0, fill);
    ui.icon(icon, x + (w - 15.0) * 0.5, y + (h - 15.0) * 0.5, 15.0, ink);
    targets.push((rect, action));
}

impl Launcher {
    /// The start screen: hero launch card, account card, four news cards, and the
    /// Indian server list kept below them from the earlier design.
    fn draw_play_nex(
        &mut self,
        ui: &mut Ui,
        content_x: f32,
        content_w: f32,
        h: f32,
        top_y: f32,
        installed: bool,
        compact: bool,
    ) {
        let gap = if compact { 10.0 } else { 14.0 };
        let wide = content_w >= 620.0;
        let acct_w = if wide { (content_w * 0.24).clamp(196.0, 260.0) } else { content_w };
        let hero_w = if wide { content_w - acct_w - gap } else { content_w };
        // The card row, then a strip under it for the Indian server list that the
        // earlier design shipped with. The list is a shipped feature, so it gets
        // its room first and the hero takes whatever is left.
        let cols = if content_w >= 620.0 { 4 } else { 2 };
        let rows = 4usize.div_ceil(cols) as f32;
        let cards_h = (h * 0.20).clamp(92.0, 136.0);
        let grid_h = cards_h * rows + gap * (rows - 1.0);
        let hero_h = if wide {
            (h - top_y - grid_h - gap - 12.0).clamp(140.0, 430.0)
        } else {
            210.0
        };

        let mut y = top_y;
        let hero = [content_x, y, hero_w, hero_h];
        self.nex_hero_card(ui, hero, installed);
        if wide {
            let acct = [content_x + hero_w + gap, y, acct_w, hero_h];
            self.nex_account_card(ui, acct);
        }
        y += hero_h + gap;
        if !wide {
            let acct = [content_x, y, content_w, 176.0];
            self.nex_account_card(ui, acct);
            y += 176.0 + gap;
        }

        self.nex_news_row(ui, content_x, y, content_w, grid_h, compact);
    }

    /// The hero card: the backdrop picture, the version title, the modpack chip,
    /// the blurb and the launch pair.
    fn nex_hero_card(&mut self, ui: &mut Ui, rect: [f32; 4], installed: bool) {
        let [x, y, w, h] = rect;
        ui.rounded(x, y, w, h, 14.0, nex_card());
        if let Some((iw, ih, rgba)) = nex_backdrop() {
            // The picture is drawn at a whole-number multiple of its own pixels
            // in device pixels and centred on a pixel, so the card only ever
            // crops it: nothing is resampled, so it stays as sharp as the file.
            let d = ui.density.max(0.001);
            let k = ((w * d) / *iw as f32)
                .max((h * d) / *ih as f32)
                .ceil()
                .max(1.0);
            let px_w = *iw as f32 * k;
            let px_h = *ih as f32 * k;
            let cx = ((x + w * 0.5) * d).round();
            let cy = ((y + h * 0.5) * d).round();
            ui.set_clip(Some([x, y, w, h]));
            ui.image_px(
                "nex-hero",
                *iw,
                *ih,
                rgba,
                cx - px_w * 0.5,
                cy - px_h * 0.5,
                px_w,
                px_h,
            );
            ui.set_clip(None);
        }
        // Darken the left half so the text sits on it, and the bottom for the buttons.
        nex_veil(ui, [x, y, w * 0.72, h], 0.72, 0.10, true);
        nex_veil(ui, [x, y + h * 0.55, w, h * 0.45], 0.0, 0.62, false);
        ui.stroke_rounded(x, y, w, h, 14.0, 1.2, nex_border());

        let pad = 22.0;
        let mut ty = y + h * 0.26;
        ui.text_clipped(
            Face::SemiBold,
            28.0,
            x + pad,
            ty,
            w - pad * 2.0,
            my3_text(),
            &format!("Minecraft {}", horizon_core::VANILLA_VERSION),
        );
        ty += 38.0;

        // The modpack chip.
        let chip_label = "NEX MODPACK";
        let chip_w = ui.measure(Face::Medium, 9.5, chip_label) + 18.0;
        let chip = [x + pad, ty, chip_w, 20.0];
        ui.rounded(chip[0], chip[1], chip[2], chip[3], 5.0, color::with_alpha(color::hex(0x3EDC74, 255), 0.16));
        ui.centered_fit(Face::Medium, 9.5, chip, color::hex(0x3EDC74, 255), chip_label);
        ty += 30.0;

        let blurb = [
            format!(
                "The {} update is here. Run {} with Vulkan, 260 FPS in the",
                horizon_core::VANILLA_VERSION,
                horizon_core::VANILLA_VERSION
            ),
            "launcher and the Nex control hub already wired in. One tap and".to_owned(),
            "you are in the world.".to_owned(),
        ];
        let blurb_w = (w * 0.52).clamp(180.0, w - pad * 2.0);
        for line in blurb {
            ui.text_clipped(Face::Regular, 11.0, x + pad, ty, blurb_w, my3_muted(), &line);
            ty += 15.0;
        }

        // The launch pair sits at the bottom of the card.
        let btn_y = y + h - 22.0 - 50.0;
        let launch = [x + pad, btn_y, 168.0, 50.0];
        let green = color::hex(0x7BE04A, 255);
        ui.rounded(launch[0], launch[1], launch[2], launch[3], 9.0, green);
        ui.text(Face::SemiBold, 14.0, launch[0] + 16.0, launch[1] + 8.0, color::hex(0x0B1A08, 255), "LAUNCH NEX");
        let sub = if installed {
            "READY TO LAUNCH".to_owned()
        } else {
            let pct = (self.catalog.progress_fraction() * 100.0).clamp(0.0, 100.0);
            format!("{pct:.0}% READY TO LAUNCH")
        };
        ui.text(Face::Medium, 8.0, launch[0] + 16.0, launch[1] + 29.0, color::with_alpha(color::hex(0x0B1A08, 255), 0.66), &sub);
        self.targets.push((launch, Action::Play));
        let secondary = [launch[0] + launch[2] + 10.0, btn_y, 50.0, 50.0];
        nex_icon_button(
            ui,
            &mut self.targets,
            secondary,
            Icon::ArrowRight,
            color::with_alpha(nex_secondary(), 0.92),
            my3_text(),
            Action::Play,
        );
    }

    /// The account card: the character over the card's top edge, the name, the
    /// progress bar and the three account actions.
    fn nex_account_card(&mut self, ui: &mut Ui, rect: [f32; 4]) {
        let [x, y, w, h] = rect;
        let name = self.account_name();
        // The card is as tall as its contents, the way the mockup has it; Log Out
        // sits below the card, not inside it. It carries no character.
        let card_y = y;
        let card_h = (h * 0.72)
            .clamp(132.0, 300.0)
            .min(y + h - card_y - 34.0);
        ui.rounded(x, card_y, w, card_h, 14.0, nex_card());
        ui.stroke_rounded(x, card_y, w, card_h, 14.0, 1.2, nex_border());

        let inner_x = x + 16.0;
        let inner_w = w - 32.0;
        let mut cy = card_y + 16.0;
        // Progress bar: the profile's readiness.
        ui.rounded(inner_x, cy, inner_w, 4.0, 2.0, color::with_alpha(my3_text(), 0.14));
        ui.rounded(inner_x, cy, inner_w, 4.0, 2.0, nex_primary());
        cy += 22.0;

        ui.centered_fit(Face::SemiBold, 16.0, [inner_x, cy, inner_w, 20.0], my3_text(), &name);
        cy += 34.0;

        let manage_w = inner_w - 42.0;
        nex_button(
            ui,
            &mut self.targets,
            [inner_x, cy, manage_w, 32.0],
            "Manage Account",
            nex_primary(),
            color::hex(0xFFFFFF, 255),
            Action::Page(Page::Account),
        );
        nex_icon_button(
            ui,
            &mut self.targets,
            [inner_x + manage_w + 8.0, cy, 34.0, 32.0],
            Icon::Settings,
            nex_primary(),
            color::hex(0xFFFFFF, 255),
            Action::AccountQuickMenu,
        );
        cy += 40.0;
        nex_button(
            ui,
            &mut self.targets,
            [inner_x, cy, inner_w, 32.0],
            "Your Friends",
            nex_secondary(),
            my3_text(),
            Action::Page(Page::Friends),
        );

        let out_w = ui.measure(Face::Regular, 11.5, "Log Out");
        let out = [
            inner_x + (inner_w - out_w) * 0.5,
            card_y + card_h + 14.0,
            out_w,
            18.0,
        ];
        ui.text(Face::Regular, 11.5, out[0], out[1], my3_muted(), "Log Out");
        self.targets
            .push(([out[0] - 8.0, out[1] - 4.0, out[2] + 16.0, 26.0], Action::AskLogOut));
    }

    /// The four news cards under the hero.
    fn nex_news_row(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32, _compact: bool) {
        let cards: [(&str, &str, Action); 4] = [
            ("Run 28 is out", "Nex menus everywhere", Action::OpenNews),
            ("47 shader packs", "Tap Install to activate", Action::Page(Page::Shaders)),
            ("4 mods ready", "Zoom, minimap, recipes", Action::Page(Page::Mods)),
            ("New cosmetics", "For Nex users", Action::QuickCosmetics),
        ];
        let gap = 12.0;
        let cols = if w >= 620.0 { 4 } else { 2 };
        let rows = cards.len().div_ceil(cols);
        let cw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let ch = if rows > 1 { (h - gap * (rows as f32 - 1.0)) / rows as f32 } else { h };
        for (i, (title, sub, action)) in cards.into_iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let cx = x + col as f32 * (cw + gap);
            let cy = y + row as f32 * (ch + gap);
            let rect = [cx, cy, cw, ch];
            ui.rounded(cx, cy, cw, ch, 12.0, color::hex(0x000000, 255));
            ui.stroke_rounded(cx, cy, cw, ch, 12.0, 1.2, color::with_alpha(my3_border(), 0.75));
            ui.text_clipped(Face::SemiBold, 13.0, cx + 14.0, cy + ch - 42.0, cw - 60.0, my3_text(), title);
            ui.text_clipped(Face::Regular, 10.5, cx + 14.0, cy + ch - 22.0, cw - 60.0, my3_muted(), sub);
            let arrow = [cx + cw - 40.0, cy + ch - 40.0, 26.0, 26.0];
            ui.rounded(arrow[0], arrow[1], arrow[2], arrow[3], 7.0, color::with_alpha(color::hex(0x7C3AED, 255), 0.30));
            ui.icon(Icon::ArrowRight, arrow[0] + 6.0, arrow[1] + 6.0, 14.0, color::hex(0xD8C7FF, 255));
            self.targets.push((rect, action));
        }
    }

    /// A section screen's title block, with its Back button.
    fn nex_page_header(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, sub: &str) {
        ui.text(Face::SemiBold, 23.0, x, y, my3_text(), title);
        ui.text(Face::Regular, 11.5, x, y + 29.0, my3_muted(), sub);
        let back = [x + w - 72.0, y + 1.0, 72.0, 30.0];
        nex_button(
            ui,
            &mut self.targets,
            back,
            "Back",
            nex_secondary(),
            my3_text(),
            Action::Page(Page::Play),
        );
    }

    /// Manage Account: the profile card, then security, premium and the danger zone.
    fn draw_account_page(&mut self, ui: &mut Ui, x: f32, top: f32, w: f32, h: f32) {
        self.nex_page_header(ui, x, top, w, "Manage Account", "Your Nex profile, skin and security");
        let gap = 14.0;
        let left_w = ((w - gap) * 0.53).floor();
        let right_x = x + left_w + gap;
        let right_w = w - left_w - gap;
        let body_y = top + 52.0;
        let body_h = (h - body_y - 12.0).max(200.0);
        // A phone in landscape is shorter than the mockup, so the cards tighten
        // up rather than spilling off the bottom of the page.
        let tight = body_h < 340.0;

        // ---- profile card
        ui.rounded(x, body_y, left_w, body_h, 12.0, nex_card());
        ui.stroke_rounded(x, body_y, left_w, body_h, 12.0, 1.2, nex_border());
        let pad = 16.0;
        nex_section_label(ui, x + pad, body_y + 14.0, "PROFILE");
        let avatar = 56.0;
        ui.avatar_head_2d(x + pad, body_y + 32.0, avatar, &self.catalog.config.name);
        let name = if self.catalog.config.name.trim().is_empty() {
            "Player".to_owned()
        } else {
            self.catalog.config.name.clone()
        };
        let text_x = x + pad + avatar + 14.0;
        ui.text_clipped(Face::SemiBold, 16.0, text_x, body_y + 34.0, left_w - pad * 2.0 - avatar - 20.0, my3_text(), &name);
        let email = self.account_email();
        ui.text_clipped(Face::Regular, 11.0, text_x, body_y + 56.0, left_w - pad * 2.0 - avatar - 20.0, my3_muted(), &email);
        let chip_w = ui.measure(Face::Medium, 9.0, "PREMIUM") + 16.0;
        let chip = [text_x, body_y + 74.0, chip_w, 18.0];
        ui.rounded(chip[0], chip[1], chip[2], chip[3], 4.0, color::with_alpha(color::hex(0x8B5CF6, 255), 0.35));
        ui.centered_fit(Face::Medium, 9.0, chip, color::hex(0xD8C7FF, 255), "PREMIUM");

        let rows = [
            ("Username", name.clone()),
            ("Email", email),
            ("Member since", "Dec 2026".to_owned()),
            ("Skin model", "Classic".to_owned()),
            ("Cape", "Nex".to_owned()),
        ];
        let row_step = if tight { 26.0 } else { 32.0 };
        let mut ry = body_y + 104.0;
        for (label, value) in rows {
            ui.fill(x + pad, ry - 8.0, left_w - pad * 2.0, 1.0, color::with_alpha(my3_border(), 0.6));
            nex_row(ui, x + pad, ry + 2.0, left_w - pad * 2.0, label, &value, my3_text());
            ry += row_step;
        }
        let btn_y = (ry + 10.0).min(body_y + body_h - 76.0);
        nex_button(
            ui,
            &mut self.targets,
            [x + pad, btn_y, left_w - pad * 2.0, 32.0],
            "Change Skin",
            color::hex(0x7C3AED, 255),
            color::hex(0xFFFFFF, 255),
            Action::Page(Page::Skins),
        );
        nex_button(
            ui,
            &mut self.targets,
            [x + pad, btn_y + 40.0, left_w - pad * 2.0, 32.0],
            "Change Cape",
            nex_secondary(),
            my3_text(),
            Action::ChangeCape,
        );

        // ---- right column: security, premium, danger zone
        let sec_h = if tight { 100.0 } else { 132.0 };
        let prem_h = if tight { 104.0 } else { 116.0 };
        let danger_h = if tight { 58.0 } else { 66.0 };
        ui.rounded(right_x, body_y, right_w, sec_h, 12.0, nex_card());
        ui.stroke_rounded(right_x, body_y, right_w, sec_h, 12.0, 1.2, nex_border());
        nex_section_label(ui, right_x + pad, body_y + 12.0, "SECURITY");
        let rw = right_w - pad * 2.0;
        nex_row(ui, right_x + pad, body_y + 32.0, rw, "Password", "••••••••", my3_muted());
        nex_row(ui, right_x + pad, body_y + 52.0, rw, "Two-step login", "On", color::hex(0x3EDC74, 255));
        if !tight {
            nex_row(ui, right_x + pad, body_y + 76.0, rw, "Devices", "2 signed in", my3_text());
        }
        nex_button(
            ui,
            &mut self.targets,
            [right_x + pad, body_y + sec_h - 34.0, rw, 28.0],
            "Change Password",
            nex_secondary(),
            my3_text(),
            Action::ChangePassword,
        );

        let prem_y = body_y + sec_h + 10.0;
        ui.rounded(right_x, prem_y, right_w, prem_h, 12.0, nex_card());
        ui.stroke_rounded(right_x, prem_y, right_w, prem_h, 12.0, 1.2, nex_border());
        nex_section_label(ui, right_x + pad, prem_y + 12.0, "PREMIUM");
        nex_row(ui, right_x + pad, prem_y + 32.0, rw, "Plan", "Premium $10/m", my3_text());
        nex_row(ui, right_x + pad, prem_y + 54.0, rw, "Renews", "12 Jan 2027", my3_text());
        nex_button(
            ui,
            &mut self.targets,
            [right_x + pad, prem_y + prem_h - 34.0, rw, 28.0],
            "Manage Subscription",
            nex_secondary(),
            my3_text(),
            Action::ManageSubscription,
        );

        // The danger zone sits at the bottom of the column, the way the mockup has it.
        let danger_y = (body_y + body_h - danger_h).max(prem_y + prem_h + 10.0);
        if danger_y + danger_h <= body_y + body_h + 0.5 {
            ui.rounded(right_x, danger_y, right_w, danger_h, 12.0, nex_card());
            ui.stroke_rounded(right_x, danger_y, right_w, danger_h, 12.0, 1.2, color::with_alpha(color::hex(0xF87171, 255), 0.55));
            nex_section_label(ui, right_x + pad, danger_y + 11.0, "DANGER ZONE");
            nex_button(
                ui,
                &mut self.targets,
                [right_x + pad, danger_y + danger_h - 34.0, rw, 28.0],
                "Delete Account",
                color::with_alpha(color::hex(0xF87171, 255), 0.14),
                color::hex(0xF87171, 255),
                Action::DeleteAccount,
            );
        }
    }

    /// The name the card shows: the configured player name, else the signed-in
    /// username, else the local part of the account email.
    fn account_name(&self) -> String {
        let configured = self.catalog.config.name.trim();
        if !configured.is_empty() {
            return configured.to_owned();
        }
        let typed = self.login.username.trim();
        if !typed.is_empty() {
            return typed.to_owned();
        }
        if let Some(profile) = &self.login.profile {
            let local = profile.split('@').next().unwrap_or("").trim();
            if !local.is_empty() {
                return local.to_owned();
            }
        }
        "Player".to_owned()
    }

    /// The account's email, or a placeholder when the session has none.
    fn account_email(&self) -> String {
        self.login
            .profile
            .clone()
            .map(|p| p)
            .filter(|p| p.contains('@'))
            .unwrap_or_else(|| "not signed in".to_owned())
    }

    /// Your Friends: the search field, the filter chips and the rows.
    fn draw_friends_page(&mut self, ui: &mut Ui, x: f32, top: f32, w: f32, h: f32) {
        self.nex_page_header(ui, x, top, w, "Your Friends", "12 friends · 4 online now");
        let add = [x + w - 72.0, top + 1.0, 72.0, 30.0];
        ui.rounded(add[0], add[1], add[2], add[3], 8.0, color::hex(0x7C3AED, 255));
        ui.centered_fit(Face::Medium, 11.5, add, color::hex(0xFFFFFF, 255), "+ Add Friend");
        self.targets.push((add, Action::AddFriend));

        let mut y = top + 52.0;
        let search = [x, y, w, 34.0];
        ui.rounded(search[0], search[1], search[2], search[3], 9.0, nex_secondary());
        ui.stroke_rounded(search[0], search[1], search[2], search[3], 9.0, 1.2, my3_border());
        ui.icon(Icon::Search, search[0] + 12.0, search[1] + 9.0, 15.0, my3_muted());
        ui.text(Face::Regular, 11.5, search[0] + 36.0, search[1] + 9.0, my3_muted(), "Search friends");
        self.targets.push((search, Action::Field("friends_search")));
        y += 44.0;

        let tabs = [("All 12", 0u8), ("Online 4", 1), ("Requests 2", 2)];
        let mut tx = x;
        for (label, tab) in tabs {
            let tw = ui.measure(Face::Medium, 11.0, label) + 24.0;
            let active = self.friends_tab == tab;
            let rect = [tx, y, tw, 26.0];
            ui.rounded(rect[0], rect[1], rect[2], rect[3], 6.0, if active { color::with_alpha(color::hex(0x7C3AED, 255), 0.35) } else { nex_secondary() });
            if active {
                ui.stroke_rounded(rect[0], rect[1], rect[2], rect[3], 6.0, 1.0, color::hex(0x8B5CF6, 255));
            }
            ui.centered_fit(Face::Medium, 11.0, rect, if active { my3_text() } else { my3_muted() }, label);
            self.targets.push((rect, Action::FriendsTab(tab)));
            tx += tw + 8.0;
        }
        y += 38.0;

        // Placeholder rows: the friends backend is not wired into the launcher yet.
        let friends: [(&str, &str, &str, bool); 6] = [
            ("Steve", "In a world · Survival 26.3", "Join", true),
            ("Alex", "Playing Skyblock", "Join", true),
            ("Mira", "In the launcher", "Message", true),
            ("Zara", "Playing Bedwars", "Join", true),
            ("Kai", "Last seen 2h ago", "", false),
            ("Dev", "Last seen yesterday", "", false),
        ];
        let row_h = 48.0;
        let row_gap = 8.0;
        let mut ry = y;
        for (i, (name, sub, action_label, online)) in friends.iter().enumerate() {
            if ry + row_h > h - 8.0 {
                break;
            }
            if self.friends_tab == 1 && !*online {
                continue;
            }
            if self.friends_tab == 2 {
                break;
            }
            let rect = [x, ry, w, row_h];
            ui.rounded(rect[0], rect[1], rect[2], rect[3], 10.0, nex_card());
            ui.stroke_rounded(rect[0], rect[1], rect[2], rect[3], 10.0, 1.0, nex_border());
            let av = 28.0;
            let palette = [0x2F855A, 0x4C51BF, 0xB83280, 0x9C4221, 0x2B6CB0, 0x553C9A];
            ui.rounded(x + 12.0, ry + (row_h - av) * 0.5, av, av, 7.0, color::hex(palette[i % palette.len()], 255));
            let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            ui.centered_fit(Face::SemiBold, 12.0, [x + 12.0, ry + (row_h - av) * 0.5, av, av], color::hex(0xFFFFFF, 255), &initial);
            ui.text_clipped(Face::SemiBold, 12.5, x + 50.0, ry + 10.0, (w - 220.0).max(80.0), my3_text(), name);
            ui.text_clipped(Face::Regular, 10.5, x + 50.0, ry + 28.0, (w - 220.0).max(80.0), my3_muted(), sub);
            if !action_label.is_empty() {
                let bw = ui.measure(Face::Medium, 10.5, action_label) + 24.0;
                let b = [x + 148.0, ry + (row_h - 24.0) * 0.5, bw, 24.0];
                ui.rounded(b[0], b[1], b[2], b[3], 6.0, color::with_alpha(color::hex(0x7C3AED, 255), 0.30));
                ui.centered_fit(Face::Medium, 10.5, b, my3_text(), action_label);
                self.targets.push((b, Action::FriendAction(i)));
            }
            let dot = 7.0;
            ui.rounded(x + w - 22.0, ry + (row_h - dot) * 0.5, dot, dot, dot * 0.5, if *online { color::hex(0x3EDC74, 255) } else { color::with_alpha(my3_muted(), 0.6) });
            ry += row_h + row_gap;
        }
    }

    /// One news card, opened as a page.
    fn draw_news_page(&mut self, ui: &mut Ui, x: f32, top: f32, w: f32, h: f32) {
        self.nex_page_header(ui, x, top, w, "Run 28 is out", "Launcher news");
        let mut y = top + 52.0;
        let band_h = 168.0;
        ui.rounded(x, y, w, band_h, 12.0, nex_card());
        nex_veil(ui, [x + w * 0.55, y, w * 0.45, band_h], 0.0, 0.55, true);
        ui.stroke_rounded(x, y, w, band_h, 12.0, 1.0, nex_border());
        let chip_w = ui.measure(Face::Medium, 9.5, "UPDATE") + 18.0;
        let chip = [x + 18.0, y + 18.0, chip_w, 19.0];
        ui.rounded(chip[0], chip[1], chip[2], chip[3], 4.0, color::with_alpha(color::hex(0x3EDC74, 255), 0.18));
        ui.centered_fit(Face::Medium, 9.5, chip, color::hex(0x3EDC74, 255), "UPDATE");
        ui.text(Face::SemiBold, 24.0, x + 18.0, y + 88.0, my3_text(), "Run 28 is out");
        ui.text(Face::Regular, 10.5, x + 18.0, y + 124.0, my3_muted(), "Today · Nex team · 2 min read");
        y += band_h + 18.0;

        let body = [
            "Run 28 brings the Nex menus everywhere: the launcher, the in game pause screen and the world list all use the same dark skin now.",
            "What is new: 47 shader packs, 4 mods ready to install, faster downloads and a new account panel with your character on top.",
            "Fixed: the launcher no longer freezes when a world is loading in the background.",
        ];
        for line in body {
            ui.text_clipped(Face::Regular, 11.5, x, y, w, my3_text(), line);
            y += 30.0;
        }

        let btn_y = h - 52.0;
        nex_button(
            ui,
            &mut self.targets,
            [x, btn_y, 168.0, 34.0],
            "Update Now",
            color::hex(0x7C3AED, 255),
            color::hex(0xFFFFFF, 255),
            Action::NewsUpdate,
        );
        nex_button(
            ui,
            &mut self.targets,
            [x + 180.0, btn_y, 140.0, 34.0],
            "Later",
            nex_secondary(),
            my3_text(),
            Action::CloseNews,
        );
    }

    /// The compact settings screen the quick menu opens.
    fn draw_nex_settings_page(&mut self, ui: &mut Ui, x: f32, top: f32, w: f32, h: f32) {
        self.nex_page_header(ui, x, top, w, "Settings", "Appearance, game and downloads");
        let gap = 14.0;
        let left_w = ((w - gap) * 0.53).floor();
        let right_x = x + left_w + gap;
        let right_w = w - left_w - gap;
        let body_y = top + 52.0;
        let pad = 16.0;
        let body_h = (h - body_y - 12.0).max(220.0);

        // ---- appearance
        ui.rounded(x, body_y, left_w, body_h, 12.0, nex_card());
        ui.stroke_rounded(x, body_y, left_w, body_h, 12.0, 1.2, nex_border());
        nex_section_label(ui, x + pad, body_y + 14.0, "APPEARANCE");
        let rw = left_w - pad * 2.0;
        let mut ry = body_y + 36.0;
        ui.text(Face::Regular, 12.0, x + pad, ry, my3_text(), "Theme");
        // The label is the door to the full settings screen (themes, controls,
        // video, diagnostics, accounts); the dots and the rest of the row are not.
        let label_w = ui.measure(Face::Regular, 12.0, "Theme");
        self.targets.push((
            [x + pad - 4.0, ry - 14.0, label_w + 12.0, 48.0],
            Action::SettingsCat(SettingsCategory::Theme),
        ));
        // The seven presets, one dot each, right-aligned inside the card. A dot
        // applies its preset on the spot.
        {
            use horizon_client::ui_theme::ThemePreset;
            let dot = 14.0;
            let gap = 10.0;
            let edge = x + pad + rw - 14.0;
            let count = ThemePreset::ALL.len() as f32;
            let group = count * dot + (count - 1.0) * gap;
            let mut sx = edge - group;
            for preset in ThemePreset::ALL {
                let (_, _, accent, ..) = preset.palette_rgb();
                // Feather Black's accent is a red within a shade of Ember's, so the
                // monochrome theme takes a light neutral dot instead and stays
                // distinguishable at a glance.
                let accent = if preset == ThemePreset::FeatherBlack {
                    0xE6E9EF
                } else {
                    accent
                };
                let cy = ry + 6.0 - dot * 0.5;
                ui.rounded(sx, cy, dot, dot, dot * 0.5, color::hex(accent, 255));
                if preset == self.catalog.config.theme.preset {
                    ui.stroke_rounded(
                        sx - 2.5,
                        cy - 2.5,
                        dot + 5.0,
                        dot + 5.0,
                        (dot + 5.0) * 0.5,
                        1.6,
                        color::hex(0xFFFFFF, 235),
                    );
                }
                self.targets
                    .push(([sx - 5.0, ry - 7.0, dot + 10.0, 30.0], Action::SelectThemePreset(preset)));
                sx += dot + gap;
            }
        }
        ry += 40.0;

        ui.text(Face::Regular, 12.0, x + pad, ry, my3_text(), "GUI scale");
        let mut slider_w = (rw * 0.5).max(80.0);
        let mut slider_x = x + pad + rw - slider_w - 52.0;
        // While this slider is being dragged the interface rescales under it, so
        // the track is pinned to the device position it had when the finger went
        // down; the finger and the picture then keep agreeing for the whole drag.
        let scale_drag = ACTIVE_SLIDER_DRAG
            .with(|c| c.get())
            .filter(|(action, _, _)| *action == Action::UiScale);
        if scale_drag.is_some()
            && let Some([px_x, px_w]) = self.slider_px
        {
            let d = ui.density.max(0.001);
            slider_x = px_x / d;
            slider_w = (px_w / d).max(24.0);
        }
        ui.rounded(slider_x, ry + 6.0, slider_w, 4.0, 2.0, color::with_alpha(my3_text(), 0.15));
        let pct = if self.catalog.config.ui_scale_percent == 0 {
            100
        } else {
            self.catalog.config.ui_scale_percent.clamp(85, 130)
        };
        let frac = ((pct as f32 - 85.0) / 45.0).clamp(0.0, 1.0);
        ui.rounded(slider_x, ry + 6.0, slider_w * frac.max(0.04), 4.0, 2.0, color::hex(0x8B5CF6, 255));
        ui.rounded(slider_x + slider_w * frac - 6.0, ry + 2.0, 12.0, 12.0, 6.0, color::hex(0xFFFFFF, 255));
        let scale_label = format!("{pct}%");
        ui.text(Face::Regular, 11.0, slider_x + slider_w + 12.0, ry + 2.0, my3_text(), &scale_label);
        // A real slider: the touch that lands on the track sets the value and
        // keeps setting it while the finger drags.
        if let Some(c) = ui.clip_rect([slider_x - 12.0, ry - 6.0, slider_w + 24.0, 30.0]) {
            SLIDER_TRACK_TARGETS.with(|t| t.borrow_mut().push((c, Action::UiScale, slider_x, slider_w)));
        }
        ry += 40.0;

        // The account card carries no character, so it has no toggle either.
        for (label, on, action) in [(
            "Dark background",
            self.catalog.config.dark_background,
            Action::ToggleDarkBackground,
        )] {
            ui.text(Face::Regular, 12.0, x + pad, ry, my3_text(), label);
            let tw = 38.0;
            let tx = x + pad + rw - tw;
            ui.rounded(tx, ry - 4.0, tw, 20.0, 10.0, if on { color::hex(0x7C3AED, 255) } else { color::with_alpha(my3_text(), 0.18) });
            let knob = 14.0;
            let kx = if on { tx + tw - knob - 3.0 } else { tx + 3.0 };
            ui.rounded(kx, ry - 1.0, knob, knob, knob * 0.5, color::hex(0xFFFFFF, 255));
            self.targets.push(([tx - 4.0, ry - 8.0, tw + 8.0, 28.0], action));
            ry += 38.0;
        }

        // ---- game and downloads
        let mut gy = body_y;
        let game_h = (body_h * 0.47).clamp(120.0, 140.0);
        ui.rounded(right_x, gy, right_w, game_h, 12.0, nex_card());
        ui.stroke_rounded(right_x, gy, right_w, game_h, 12.0, 1.2, nex_border());
        nex_section_label(ui, right_x + pad, gy + 14.0, "GAME");
        let rw2 = right_w - pad * 2.0;
        nex_row(ui, right_x + pad, gy + 36.0, rw2, "Memory", "4 GB", my3_text());
        nex_row(ui, right_x + pad, gy + 62.0, rw2, "Renderer", self.catalog.config.renderer.label(), my3_text());
        nex_row(ui, right_x + pad, gy + 88.0, rw2, "Java arguments", "Default", my3_text());
        gy += game_h + 12.0;

        let dl_h = (body_h - game_h - 12.0).clamp(120.0, 140.0);
        ui.rounded(right_x, gy, right_w, dl_h, 12.0, nex_card());
        ui.stroke_rounded(right_x, gy, right_w, dl_h, 12.0, 1.2, nex_border());
        nex_section_label(ui, right_x + pad, gy + 14.0, "DOWNLOADS");
        nex_row(ui, right_x + pad, gy + 36.0, rw2, "Folder", "/storage/Nex", my3_text());
        nex_row(ui, right_x + pad, gy + 62.0, rw2, "Language", "English", my3_text());
        let run = format!("Run {}", crate::backend::VERSION);
        nex_row(ui, right_x + pad, gy + 88.0, rw2, "Version", &run, my3_text());
    }

    /// The small square quick menu, drawn over the page.
    fn draw_quick_menu(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let t = self.anim.quick_t.clamp(0.0, 1.0);
        ui.rounded(
            0.0,
            0.0,
            w,
            h,
            0.0,
            horizon_client::hud::rgba(0, 0, 0, (120.0 * t) as u8),
        );
        let items: [(&str, Icon, Action); 5] = [
            ("Profile", Icon::Skins, Action::QuickProfile),
            ("Cosmetics", Icon::Packs, Action::QuickCosmetics),
            ("Redeem Code", Icon::Plus, Action::QuickRedeem),
            ("Settings", Icon::Settings, Action::QuickSettings),
            ("Help", Icon::FileText, Action::QuickHelp),
        ];
        let row_h = 38.0;
        let menu_h = row_h * items.len() as f32 + 12.0;
        let menu_w = 190.0 * (0.94 + 0.06 * t);
        let x = (w - menu_w - 40.0).max(12.0);
        let y = ((h - menu_h) * 0.5).max(60.0) + (1.0 - t) * 6.0;
        ui.rounded(x, y, menu_w, menu_h, 12.0, nex_secondary());
        ui.stroke_rounded(x, y, menu_w, menu_h, 12.0, 1.2, color::with_alpha(nex_primary(), 0.45));
        for (i, (label, icon, action)) in items.into_iter().enumerate() {
            let ry = y + 6.0 + i as f32 * row_h;
            let rect = [x + 6.0, ry, menu_w - 12.0, row_h - 2.0];
            ui.icon(icon, rect[0] + 8.0, rect[1] + (row_h - 15.0) * 0.5, 15.0, nex_primary());
            ui.text(Face::Medium, 12.0, rect[0] + 32.0, rect[1] + 9.0, my3_text(), label);
            self.targets.push((rect, action));
        }
        // Any tap outside the menu closes it.
        self.targets.push(([0.0, 0.0, x, h], Action::CloseQuickMenu));
    }

    /// The links under the social row: X, YouTube, Instagram, Support, Telegram.
    fn draw_social_menu(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let t = self.anim.social_t.clamp(0.0, 1.0);
        let panel_w = 196.0 * (0.97 + 0.03 * t);
        let x = 70.0;
        let y = 44.0 + (1.0 - t) * 4.0;
        let row_h = 34.0;
        let items = SOCIAL_LINKS;
        let panel_h = 8.0 + items.len() as f32 * row_h + 6.0;
        self.targets.push(([0.0, 0.0, x, h], Action::CloseSocialMenu));
        self.targets.push((
            [x + panel_w, 0.0, (w - x - panel_w).max(0.0), h],
            Action::CloseSocialMenu,
        ));
        self.targets.push((
            [0.0, y + panel_h, w, (h - y - panel_h).max(0.0)],
            Action::CloseSocialMenu,
        ));
        ui.rounded(x, y, panel_w, panel_h, 12.0, nex_secondary());
        ui.stroke_rounded(x, y, panel_w, panel_h, 12.0, 1.2, nex_border());
        for (i, (label, _url)) in items.iter().enumerate() {
            let ry = y + 6.0 + i as f32 * row_h;
            let rect = [x + 6.0, ry, panel_w - 12.0, row_h - 2.0];
            ui.text(Face::Medium, 12.0, rect[0] + 12.0, rect[1] + 9.0, my3_text(), label);
            ui.icon(
                Icon::ArrowRight,
                rect[0] + rect[2] - 22.0,
                rect[1] + (row_h - 13.0) * 0.5,
                13.0,
                my3_muted(),
            );
            self.targets.push((rect, Action::SocialLink(i as u8)));
        }
    }

    /// The status line: a dark panel with the purple accent, the way the account
    /// card is built. Text that does not fit scrolls through it, with a fade at
    /// the right edge so it is obvious there is more.
    fn draw_status_toast(
        &mut self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        max_w: f32,
        text: &str,
        is_error: bool,
    ) {
        if text.trim().is_empty() || max_w <= 60.0 {
            return;
        }
        let t = self.anim.toast_anim.clamp(0.0, 1.0);
        let h = 36.0;
        let text_w = ui.measure(Face::SemiBold, 12.0, text);
        let panel_w = (text_w + 62.0).clamp(160.0, max_w);
        let by = y + (1.0 - t) * 8.0;
        ui.rounded(x, by, panel_w, h, 8.0, nex_card());
        ui.stroke_rounded(x, by, panel_w, h, 8.0, 1.4, nex_primary());
        let mx = x + 16.0;
        let my = by + h * 0.5 - 7.0;
        if is_error {
            ui.icon(Icon::Close, mx, my, 14.0, nex_primary());
        } else {
            ui.icon(Icon::Check, mx, my, 14.0, nex_primary());
        }
        let inner_x = x + 38.0;
        let inner_w = panel_w - 52.0;
        let ty = by + 11.0;
        if text_w <= inner_w {
            ui.text(Face::SemiBold, 12.0, inner_x, ty, my3_text(), text);
        } else {
            let cycle = text_w + 64.0;
            let phase = (self.anim.intro_elapsed * 38.0) % cycle;
            ui.set_clip(Some([inner_x, by, inner_w, h]));
            ui.text(Face::SemiBold, 12.0, inner_x - phase, ty, my3_text(), text);
            ui.text(
                Face::SemiBold,
                12.0,
                inner_x - phase + cycle,
                ty,
                my3_text(),
                text,
            );
            ui.set_clip(None);
            // Fade the right edge into the panel so the cut reads as "more".
            for i in 0..12 {
                let a = i as f32 / 11.0;
                ui.fill(
                    inner_x + inner_w - 24.0 + i as f32 * 2.0,
                    by + 2.0,
                    2.0,
                    h - 4.0,
                    color::with_alpha(color::hex(0x0B0D12, 255), a * 0.94),
                );
            }
        }
    }

    /// The notifications dropdown: updates, activity, and the two footer actions.
    fn draw_notifications(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let t = self.anim.notes_t.clamp(0.0, 1.0);
        let panel_w = (w - 32.0).min(320.0) * (0.97 + 0.03 * t);
        let x = (w - panel_w - 12.0).max(8.0);
        let y = 46.0 + (1.0 - t) * 4.0;
        let row_h = 44.0;
        let head_h = 30.0;
        let cleared = self.notifications_cleared;
        let rows: [(&str, &str, &str); 4] = [
            ("UPDATE", "Run 28 is out", "Nex menus everywhere"),
            ("UPDATE", "47 shader packs", "Tap Install to activate"),
            ("ACTIVITY", "259 Nex mods available", "10 per page, tap Install to enable"),
            ("ACTIVITY", "Your Friends", "4 of 12 online now"),
        ];
        let shown = if cleared { 0 } else { rows.len() };
        let body_h = if cleared { 56.0 } else { shown as f32 * row_h };
        let panel_h = head_h + body_h + 44.0;
        // A tap anywhere outside closes the panel.
        self.targets.push(([0.0, 0.0, x, h], Action::CloseNotifications));
        self.targets.push((
            [x + panel_w, 0.0, (w - x - panel_w).max(0.0), h],
            Action::CloseNotifications,
        ));
        self.targets
            .push(([0.0, y + panel_h, w, (h - y - panel_h).max(0.0)], Action::CloseNotifications));
        ui.rounded(x, y, panel_w, panel_h, 12.0, nex_secondary());
        ui.stroke_rounded(x, y, panel_w, panel_h, 12.0, 1.2, nex_border());
        ui.text(Face::SemiBold, 13.0, x + 14.0, y + 9.0, my3_text(), "Notifications");
        let close = [x + panel_w - 32.0, y + 4.0, 28.0, 24.0];
        ui.icon(Icon::Close, close[0] + 7.0, close[1] + 5.0, 14.0, my3_muted());
        self.targets.push((close, Action::CloseNotificationsButton));
        let mut ry = y + head_h;
        if cleared {
            ui.text(Face::Regular, 11.5, x + 14.0, ry + 16.0, my3_muted(), "You are all caught up.");
        }
        for (kind, title, sub) in rows.into_iter().take(shown) {
            ui.fill(x + 14.0, ry, panel_w - 28.0, 1.0, nex_border());
            ui.text(Face::Medium, 8.0, x + 14.0, ry + 8.0, nex_primary(), kind);
            ui.text_clipped(Face::Medium, 11.5, x + 14.0, ry + 20.0, panel_w - 40.0, my3_text(), title);
            ui.text_clipped(Face::Regular, 10.0, x + 14.0, ry + 34.0, panel_w - 40.0, my3_muted(), sub);
            ry += row_h;
        }
        let foot = y + panel_h - 40.0;
        let bw = (panel_w - 40.0) * 0.5;
        nex_button(
            ui,
            &mut self.targets,
            [x + 14.0, foot, bw, 28.0],
            "Clear all",
            nex_card(),
            my3_text(),
            Action::ClearNotifications,
        );
        nex_button(
            ui,
            &mut self.targets,
            [x + 14.0 + bw + 12.0, foot, bw, 28.0],
            "View all",
            nex_primary(),
            color::hex(0xFFFFFF, 255),
            Action::ViewAllNotifications,
        );
    }

    /// The log-out confirmation.
    fn draw_logout_confirm(&mut self, ui: &mut Ui, w: f32, h: f32) {
        let t = self.anim.logout_t.clamp(0.0, 1.0);
        ui.rounded(
            0.0,
            0.0,
            w,
            h,
            0.0,
            horizon_client::hud::rgba(0, 0, 0, (190.0 * t) as u8),
        );
        let mh = 168.0;
        let mw = (w - 32.0).min(360.0) * (0.94 + 0.06 * t);
        let x = (w - mw) * 0.5;
        let y = (h - mh) * 0.5 + (1.0 - t) * 8.0;
        ui.rounded(x, y, mw, mh, 12.0, nex_secondary());
        ui.stroke_rounded(x, y, mw, mh, 12.0, 1.4, nex_primary());
        ui.text(Face::SemiBold, 17.0, x + 20.0, y + 20.0, my3_text(), "Log out of Nex?");
        let body = [
            "You will need to sign in again before you can",
            "launch a game. Your worlds and settings stay on",
            "this device.",
        ];
        let mut by = y + 52.0;
        for line in body {
            ui.text(Face::Regular, 11.5, x + 20.0, by, my3_muted(), line);
            by += 17.0;
        }
        let bw = (mw - 52.0) * 0.5;
        nex_button(
            ui,
            &mut self.targets,
            [x + 20.0, y + mh - 52.0, bw, 32.0],
            "Cancel",
            nex_secondary(),
            my3_text(),
            Action::CancelLogOut,
        );
        nex_button(
            ui,
            &mut self.targets,
            [x + 32.0 + bw, y + mh - 52.0, bw, 32.0],
            "Log Out",
            color::hex(0x7C3AED, 255),
            color::hex(0xFFFFFF, 255),
            Action::ConfirmLogOut,
        );
    }
}
