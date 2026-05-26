use crate::core::{
    AppTheme, LogBuffer, LogStream, PathValidation, PersistedSettings, RunnerEvent, RunnerState,
    SingBoxCommandSpec, SingBoxRunner, normalize_path_input, validate_config_path,
    validate_data_dir, validate_sing_box_path,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, TextStyle, Ui, UiBuilder, ViewportCommand, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_DARK_MODE, ICON_FOLDER_OPEN, ICON_HOME, ICON_LIGHT_MODE, ICON_LIST_ALT, ICON_PLAY_ARROW,
    ICON_SETTINGS, ICON_STOP,
};

const GREEN: Color32 = Color32::from_rgb(86, 201, 94);
const RED: Color32 = Color32::from_rgb(236, 91, 91);
const TITLE_BAR_HEIGHT: f32 = 36.0;
const TAB_BAR_HEIGHT: f32 = 64.0;
const BODY_FONT_SIZE: f32 = 16.0;
const ICON_FONT_SIZE: f32 = 22.0;

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    bg_soft: Color32,
    control: Color32,
    control_hover: Color32,
    control_active: Color32,
    text: Color32,
    muted: Color32,
    border: Color32,
    tab_active: Color32,
    tab_hover: Color32,
    log_stdout: Color32,
    log_stderr: Color32,
    log_system: Color32,
}

impl AppTheme {
    fn palette(self) -> Palette {
        match self {
            AppTheme::Dark => Palette {
                bg: Color32::from_rgb(21, 27, 36),
                bg_soft: Color32::from_rgb(26, 33, 44),
                control: Color32::from_rgb(31, 39, 51),
                control_hover: Color32::from_rgb(48, 58, 74),
                control_active: Color32::from_rgb(56, 68, 84),
                text: Color32::from_rgb(242, 245, 250),
                muted: Color32::from_rgb(164, 173, 187),
                border: Color32::from_rgb(45, 54, 68),
                tab_active: Color32::from_rgb(37, 46, 60),
                tab_hover: Color32::from_rgb(33, 41, 54),
                log_stdout: Color32::from_rgb(192, 205, 221),
                log_stderr: Color32::from_rgb(255, 174, 174),
                log_system: Color32::from_rgb(164, 213, 172),
            },
            AppTheme::Light => Palette {
                bg: Color32::from_rgb(248, 244, 236),
                bg_soft: Color32::from_rgb(238, 231, 219),
                control: Color32::from_rgb(255, 252, 246),
                control_hover: Color32::from_rgb(232, 223, 209),
                control_active: Color32::from_rgb(221, 211, 195),
                text: Color32::from_rgb(43, 36, 29),
                muted: Color32::from_rgb(112, 100, 87),
                border: Color32::from_rgb(216, 205, 188),
                tab_active: Color32::from_rgb(255, 252, 246),
                tab_hover: Color32::from_rgb(242, 235, 224),
                log_stdout: Color32::from_rgb(70, 58, 47),
                log_stderr: Color32::from_rgb(172, 60, 48),
                log_system: Color32::from_rgb(66, 124, 77),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Logs,
    Home,
    Settings,
}

pub struct SingbootApp {
    screen: Screen,
    settings: PersistedSettings,
    runner: SingBoxRunner,
    logs: LogBuffer,
}

impl SingbootApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_material_icons::initialize(&cc.egui_ctx);
        let settings = PersistedSettings::load();
        setup_style(&cc.egui_ctx, settings.theme);

        let mut logs = LogBuffer::new(200, 1024);
        logs.push(LogStream::System, "ready");

        Self {
            screen: Screen::Home,
            settings,
            runner: SingBoxRunner::new(),
            logs,
        }
    }

    fn handle_runner_events(&mut self) {
        for event in self.runner.poll_events() {
            match event {
                RunnerEvent::Started => {
                    self.logs.push(LogStream::System, "started");
                }
                RunnerEvent::LogLine { stream, line } => self.logs.push(stream, line),
                RunnerEvent::Exited(status) => {
                    self.logs
                        .push(LogStream::System, format!("exited: {status}"));
                }
                RunnerEvent::Error(message) => {
                    self.logs.push(LogStream::System, message);
                }
            }
        }
    }

    fn start_or_stop(&mut self) {
        match self.runner.state() {
            RunnerState::Running => self.runner.stop(),
            RunnerState::Stopped => {
                let sing_box_path = normalize_path_input(&self.settings.sing_box_path);
                let config_path = normalize_path_input(&self.settings.config_path);
                let data_dir = normalize_path_input(&self.settings.data_dir);
                let exe_validation = validate_sing_box_path(&sing_box_path);
                let config_validation = validate_config_path(&config_path);
                let data_validation = validate_data_dir(&data_dir);
                if !exe_validation.is_valid() {
                    self.logs.push(
                        LogStream::System,
                        format!("invalid core: {}", exe_validation.message()),
                    );
                    return;
                }
                if !config_validation.is_valid() {
                    self.logs.push(
                        LogStream::System,
                        format!("invalid config: {}", config_validation.message()),
                    );
                    return;
                }
                if !data_validation.is_valid() {
                    self.logs.push(
                        LogStream::System,
                        format!("invalid data dir: {}", data_validation.message()),
                    );
                    return;
                }

                self.logs.clear();
                self.logs.push(LogStream::System, "starting sing-box...");
                let spec = SingBoxCommandSpec::new(sing_box_path, config_path, data_dir);
                self.runner.start(spec);
            }
        }
    }

    fn persist_settings(&mut self) {
        self.normalize_path_settings();
        if let Err(err) = self.settings.save() {
            self.logs
                .push(LogStream::System, format!("settings save failed: {err}"));
        }
    }

    fn normalize_path_settings(&mut self) {
        self.settings.sing_box_path = normalize_path_input(&self.settings.sing_box_path)
            .display()
            .to_string();
        self.settings.config_path = normalize_path_input(&self.settings.config_path)
            .display()
            .to_string();
        self.settings.data_dir = normalize_path_input(&self.settings.data_dir)
            .display()
            .to_string();
    }

    fn close_app(&mut self, ctx: &egui::Context) {
        self.runner.stop();
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn show_title_bar(&mut self, ui: &mut Ui) {
        let palette = self.settings.theme.palette();
        let rect = ui.max_rect();
        let title_rect = Rect::from_min_size(rect.min, vec2(rect.width(), TITLE_BAR_HEIGHT));
        let response = ui.allocate_rect(title_rect, Sense::click_and_drag());
        if response.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }

        ui.painter()
            .rect_filled(title_rect, CornerRadius::ZERO, palette.bg);
        ui.painter().line_segment(
            [title_rect.left_bottom(), title_rect.right_bottom()],
            Stroke::new(1.0, palette.border),
        );

        let button_y = title_rect.center().y;
        if title_button(ui, pos2(title_rect.right() - 86.0, button_y), "−", palette).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if title_button(ui, pos2(title_rect.right() - 54.0, button_y), "□", palette).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(true));
        }
        if title_button(ui, pos2(title_rect.right() - 22.0, button_y), "×", palette).clicked() {
            self.close_app(ui.ctx());
        }
    }

    fn show_home(&mut self, ui: &mut Ui) {
        let outer = ui.available_rect_before_wrap().shrink2(vec2(28.0, 24.0));

        ui.scope_builder(UiBuilder::new().max_rect(outer), |ui| {
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.add_space((ui.available_height() - 150.0).max(0.0) * 0.5);
                if power_button(ui, self.runner.state()).clicked() {
                    self.start_or_stop();
                }
            });
        });
    }

    fn show_logs(&mut self, ui: &mut Ui) {
        let outer = ui.available_rect_before_wrap().shrink2(vec2(28.0, 24.0));

        ui.scope_builder(UiBuilder::new().max_rect(outer), |ui| {
            ui.set_clip_rect(outer);
            log_view(ui, &self.logs, "logs-scroll");
        });
    }

    fn show_settings(&mut self, ui: &mut Ui) {
        let outer = ui.available_rect_before_wrap().shrink2(vec2(28.0, 24.0));

        ui.scope_builder(UiBuilder::new().max_rect(outer), |ui| {
            ui.set_clip_rect(outer);
            let before = self.settings.clone();
            let palette = self.settings.theme.palette();
            let form_width = outer.width().min(560.0);
            let form_left = outer.left() + (outer.width() - form_width) * 0.5;
            let row_height = 36.0;
            let gap = 18.0;
            let form_height = row_height * 4.0 + gap * 6.0 + 3.0;
            let mut top = (outer.center().y - form_height * 0.5).max(outer.top() + 24.0);
            let right = form_left + form_width;

            let theme_rect =
                Rect::from_min_max(pos2(form_left, top), pos2(right, top + row_height));
            theme_row(ui, theme_rect, &mut self.settings.theme, palette);
            top += row_height + gap;
            separator(ui, palette, form_left, right, top);
            top += gap + 1.0;

            let sing_box_validation = validate_sing_box_path(&self.settings.sing_box_path);
            setting_row(
                ui,
                &mut self.settings.sing_box_path,
                SettingRow {
                    rect: Rect::from_min_max(pos2(form_left, top), pos2(right, top + row_height)),
                    title: "core",
                    hint: "sing-box",
                    dialog_filter: "sing-box",
                    validation: sing_box_validation,
                    palette,
                },
            );
            top += row_height + gap;
            separator(ui, palette, form_left, right, top);
            top += gap + 1.0;

            let config_validation = validate_config_path(&self.settings.config_path);
            setting_row(
                ui,
                &mut self.settings.config_path,
                SettingRow {
                    rect: Rect::from_min_max(pos2(form_left, top), pos2(right, top + row_height)),
                    title: "config",
                    hint: "config.json",
                    dialog_filter: "json",
                    validation: config_validation,
                    palette,
                },
            );
            top += row_height + gap;
            separator(ui, palette, form_left, right, top);
            top += gap + 1.0;

            let data_validation = validate_data_dir(&self.settings.data_dir);
            setting_row(
                ui,
                &mut self.settings.data_dir,
                SettingRow {
                    rect: Rect::from_min_max(pos2(form_left, top), pos2(right, top + row_height)),
                    title: "data",
                    hint: "runtime data",
                    dialog_filter: "folder",
                    validation: data_validation,
                    palette,
                },
            );

            if self.settings != before {
                if self.settings.theme != before.theme {
                    setup_style(ui.ctx(), self.settings.theme);
                }
                self.persist_settings();
            }
        });
    }
}

impl eframe::App for SingbootApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|input| input.viewport().close_requested()) {
            self.runner.stop();
        }
        self.handle_runner_events();
        if self.runner.state() == RunnerState::Running {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let palette = self.settings.theme.palette();
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, palette.bg);
        self.show_title_bar(ui);

        let content_rect = Rect::from_min_max(
            pos2(rect.left(), rect.top() + TITLE_BAR_HEIGHT),
            pos2(rect.right(), rect.bottom() - TAB_BAR_HEIGHT),
        );
        ui.scope_builder(UiBuilder::new().max_rect(content_rect), |ui| {
            match self.screen {
                Screen::Logs => self.show_logs(ui),
                Screen::Home => self.show_home(ui),
                Screen::Settings => self.show_settings(ui),
            }
        });

        let tab_rect = Rect::from_min_max(
            pos2(rect.left(), rect.bottom() - TAB_BAR_HEIGHT),
            rect.right_bottom(),
        );
        ui.scope_builder(UiBuilder::new().max_rect(tab_rect), |ui| {
            show_tab_bar(ui, &mut self.screen, palette);
        });
    }

    fn on_exit(&mut self) {
        self.runner.stop();
    }
}

fn setup_style(ctx: &egui::Context, theme: AppTheme) {
    let palette = theme.palette();
    let mut style = (*ctx.global_style()).clone();
    style.visuals = match theme {
        AppTheme::Dark => egui::Visuals::dark(),
        AppTheme::Light => egui::Visuals::light(),
    };
    style.visuals.window_fill = palette.bg;
    style.visuals.panel_fill = palette.bg;
    style.visuals.widgets.noninteractive.bg_fill = palette.bg;
    style.visuals.widgets.inactive.bg_fill = palette.control;
    style.visuals.widgets.hovered.bg_fill = palette.control_hover;
    style.visuals.widgets.active.bg_fill = palette.control_active;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    style.visuals.override_text_color = Some(palette.text);
    style.spacing.item_spacing = vec2(10.0, 10.0);
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(BODY_FONT_SIZE, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(BODY_FONT_SIZE, FontFamily::Proportional),
    );
    ctx.set_global_style(style);
}

fn title_button(ui: &mut Ui, center: Pos2, label: &str, palette: Palette) -> egui::Response {
    let rect = Rect::from_center_size(center, vec2(28.0, 24.0));
    let response = ui.allocate_rect(rect, Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 7, palette.control_hover);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(17.0),
        palette.text,
    );
    response
}

fn power_button(ui: &mut Ui, state: RunnerState) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(150.0, 150.0), Sense::click());
    let center = rect.center();
    let radius = 66.0;
    let running = state == RunnerState::Running;
    let color = if running { RED } else { GREEN };
    let fill = if running {
        Color32::from_rgba_unmultiplied(236, 91, 91, 28)
    } else {
        Color32::from_rgba_unmultiplied(86, 201, 94, 28)
    };
    let hover_fill = if running {
        Color32::from_rgba_unmultiplied(236, 91, 91, 42)
    } else {
        Color32::from_rgba_unmultiplied(86, 201, 94, 42)
    };

    ui.painter().circle_filled(
        center,
        radius,
        if response.hovered() { hover_fill } else { fill },
    );
    ui.painter()
        .circle_stroke(center, radius, Stroke::new(3.0, color));

    if running {
        let stop_rect = Rect::from_center_size(center, vec2(46.0, 46.0));
        ui.painter().text(
            stop_rect.center(),
            Align2::CENTER_CENTER,
            ICON_STOP.codepoint,
            FontId::new(54.0, ICON_STOP.font_family()),
            RED,
        );
    } else {
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            ICON_PLAY_ARROW.codepoint,
            FontId::new(64.0, ICON_PLAY_ARROW.font_family()),
            GREEN,
        );
    }

    response
}

fn log_view(ui: &mut Ui, logs: &LogBuffer, id_salt: &'static str) {
    let palette = if ui.visuals().dark_mode {
        AppTheme::Dark.palette()
    } else {
        AppTheme::Light.palette()
    };
    let width = ui.available_width().min(560.0);
    let top = ui.cursor().top();
    let left = ui.cursor().left() + (ui.available_width() - width) * 0.5;
    ui.painter().line_segment(
        [pos2(left, top), pos2(left + width, top)],
        Stroke::new(1.0, palette.border),
    );
    ui.add_space(14.0);
    ui.set_width(width);

    ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .max_height(ui.available_height().max(120.0))
        .show(ui, |ui| {
            let mut has_entries = false;
            for entry in logs.entries() {
                has_entries = true;
                let prefix = match entry.stream {
                    LogStream::Stdout => "out",
                    LogStream::Stderr => "err",
                    LogStream::System => "sys",
                };
                let color = match entry.stream {
                    LogStream::Stdout => palette.log_stdout,
                    LogStream::Stderr => palette.log_stderr,
                    LogStream::System => palette.log_system,
                };
                ui.label(
                    RichText::new(format!("[{prefix}] {}", entry.line))
                        .monospace()
                        .size(BODY_FONT_SIZE)
                        .color(color),
                );
            }

            if !has_entries {
                ui.label(
                    RichText::new("no logs")
                        .color(palette.muted)
                        .size(BODY_FONT_SIZE),
                );
            }
        });
}

fn show_tab_bar(ui: &mut Ui, screen: &mut Screen, palette: Palette) {
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, palette.bg);
    ui.painter().line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0, palette.border),
    );

    let item_width = rect.width() / 3.0;
    tab_button(
        ui,
        screen,
        Rect::from_min_max(rect.min, pos2(rect.left() + item_width, rect.bottom())),
        Screen::Logs,
        ICON_LIST_ALT,
        "logs",
        palette,
    );
    tab_button(
        ui,
        screen,
        Rect::from_min_max(
            pos2(rect.left() + item_width, rect.top()),
            pos2(rect.left() + item_width * 2.0, rect.bottom()),
        ),
        Screen::Home,
        ICON_HOME,
        "home",
        palette,
    );
    tab_button(
        ui,
        screen,
        Rect::from_min_max(pos2(rect.left() + item_width * 2.0, rect.top()), rect.max),
        Screen::Settings,
        ICON_SETTINGS,
        "settings",
        palette,
    );
}

fn tab_button(
    ui: &mut Ui,
    screen: &mut Screen,
    rect: Rect,
    target: Screen,
    icon: MaterialIcon,
    label: &'static str,
    palette: Palette,
) {
    let response = ui.allocate_rect(rect, Sense::click());
    let active = *screen == target;
    let icon_color = if active { palette.text } else { palette.muted };

    if active {
        ui.painter()
            .rect_filled(rect.shrink2(vec2(10.0, 8.0)), 8, palette.tab_active);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect.shrink2(vec2(10.0, 8.0)), 8, palette.tab_hover);
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon.codepoint,
        FontId::new(ICON_FONT_SIZE + 2.0, icon.font_family()),
        icon_color,
    );

    if response.on_hover_text(label).clicked() {
        *screen = target;
    }
}

struct SettingRow<'a> {
    rect: Rect,
    title: &'a str,
    hint: &'a str,
    dialog_filter: &'a str,
    validation: PathValidation,
    palette: Palette,
}

fn setting_row(ui: &mut Ui, value: &mut String, row: SettingRow<'_>) {
    setting_title(
        ui,
        Rect::from_min_size(row.rect.min + vec2(8.0, 0.0), vec2(50.0, row.rect.height())),
        row.title,
        row.palette,
    );

    let button_rect = Rect::from_min_size(
        pos2(row.rect.right() - 36.0, row.rect.top()),
        vec2(36.0, row.rect.height()),
    );
    let edit_rect = Rect::from_min_max(
        pos2(row.rect.left() + 64.0, row.rect.top()),
        pos2(button_rect.left() - 4.0, row.rect.bottom()),
    );
    let edit = TextEdit::singleline(value)
        .desired_width(edit_rect.width())
        .font(TextStyle::Button)
        .vertical_align(Align::Center)
        .text_color(row.palette.text)
        .hint_text(row.hint)
        .background_color(row.palette.bg_soft);
    ui.put(edit_rect, edit);

    if icon_button(ui, button_rect, ICON_FOLDER_OPEN, row.palette)
        .on_hover_text("browse")
        .clicked()
    {
        let picked = match row.dialog_filter {
            "folder" => rfd::FileDialog::new().pick_folder(),
            "json" => rfd::FileDialog::new()
                .add_filter("JSON", &["json"])
                .pick_file(),
            _ => rfd::FileDialog::new().pick_file(),
        };

        if let Some(path) = picked {
            *value = path.display().to_string();
        }
    }

    let _ = row.validation;
}

fn setting_title(ui: &mut Ui, rect: Rect, title: &str, palette: Palette) {
    ui.allocate_rect(rect, Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(BODY_FONT_SIZE),
        palette.text,
    );
}

fn theme_row(ui: &mut Ui, rect: Rect, theme: &mut AppTheme, palette: Palette) {
    setting_title(
        ui,
        Rect::from_min_size(rect.min + vec2(8.0, 0.0), vec2(50.0, rect.height())),
        "theme",
        palette,
    );
    let options_left = rect.left() + 64.0;
    let available = rect.right() - options_left;
    let option_width = ((available - 6.0) * 0.5).clamp(74.0, 90.0);
    let dark_rect = Rect::from_min_size(
        pos2(options_left, rect.top()),
        vec2(option_width, rect.height()),
    );
    let light_rect = dark_rect.translate(vec2(option_width + 6.0, 0.0));

    theme_option(
        ui,
        dark_rect,
        theme,
        AppTheme::Dark,
        ICON_DARK_MODE,
        "dark",
        palette,
    );
    theme_option(
        ui,
        light_rect,
        theme,
        AppTheme::Light,
        ICON_LIGHT_MODE,
        "light",
        palette,
    );
}

fn theme_option(
    ui: &mut Ui,
    rect: Rect,
    theme: &mut AppTheme,
    target: AppTheme,
    icon: MaterialIcon,
    label: &'static str,
    palette: Palette,
) {
    let active = *theme == target;
    let response = ui.allocate_rect(rect, Sense::click());
    let fill = if active || response.hovered() {
        if active {
            palette.tab_active
        } else {
            palette.tab_hover
        }
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 8, fill);
    }
    if active {
        ui.painter().rect_stroke(
            rect,
            8,
            Stroke::new(1.0, palette.border),
            egui::StrokeKind::Inside,
        );
    }

    let color = if active { palette.text } else { palette.muted };
    ui.painter().text(
        pos2(rect.left() + 20.0, rect.center().y),
        Align2::CENTER_CENTER,
        icon.codepoint,
        FontId::new(ICON_FONT_SIZE, icon.font_family()),
        color,
    );
    ui.painter().text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(BODY_FONT_SIZE),
        color,
    );

    if response.clicked() {
        *theme = target;
    }
}

fn icon_button(ui: &mut Ui, rect: Rect, icon: MaterialIcon, palette: Palette) -> egui::Response {
    ui.put(
        rect,
        egui::Button::new(icon.rich_text().size(ICON_FONT_SIZE).color(palette.text))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(rect.size()),
    )
}

fn separator(ui: &mut Ui, palette: Palette, left: f32, right: f32, y: f32) {
    ui.painter().line_segment(
        [pos2(left + 28.0, y), pos2(right - 28.0, y)],
        Stroke::new(1.0, palette.border),
    );
}
