use gpui::{
    AnyElement, BoxShadow, Context, Corners, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Rgba, Size, Styled, canvas, div, point, px, rgba,
};

use super::Workbench;
use super::layout::Part;
use super::part_view::CachedPart;
use crate::theme::color_mix;

const OVERLAY_RADIUS: f32 = 12.;
const OVERLAY_BLUR_SIGMA: f32 = 10.;
const OVERLAY_MARGIN: f32 = 56.;
const OVERLAY_MAXIMIZED_MARGIN: f32 = 32.;
const SIDEBAR_MAX_WIDTH: f32 = 1000.;
const SIDEBAR_MAX_HEIGHT: f32 = 580.;
const SIDEBAR_WELCOME_MAX_WIDTH: f32 = 510.;
const SIDEBAR_WELCOME_MAX_HEIGHT: f32 = 340.;
const PANEL_MAX_WIDTH: f32 = 1000.;
const PANEL_MAX_HEIGHT: f32 = 530.;
const AUXILIARY_MAX_WIDTH: f32 = 800.;
const AUXILIARY_MAX_HEIGHT: f32 = 660.;
const BLURS_BACKDROP: bool = cfg!(target_os = "macos");

#[derive(Default)]
pub(super) struct FloatingOverlays {
    pub(super) active: Option<Part>,
    pub(super) panel_maximized: bool,
    pub(super) auxiliary_maximized: bool,
}

impl Workbench {
    pub(super) fn floating_overlays_enabled(&self) -> bool {
        self.setting("workbench.floatingOverlays").as_bool().unwrap_or(false)
    }

    pub(super) fn is_floating_overlay_part(part: Part) -> bool {
        matches!(part, Part::SideBar | Part::Panel | Part::AuxiliaryBar)
    }

    fn is_sidebar_welcome_overlay(&self) -> bool {
        self.folder.is_none() && self.side_bar_view == super::SideBarView::Explorer
    }

    pub(super) fn floating_overlay_size(&self, part: Part, viewport: Size<Pixels>) -> (f32, f32) {
        let (vw, vh) = (f32::from(viewport.width), f32::from(viewport.height));
        let maximized = match part {
            Part::Panel => self.floating_overlays.panel_maximized,
            Part::AuxiliaryBar => self.floating_overlays.auxiliary_maximized,
            _ => false,
        };
        if maximized {
            return ((vw - OVERLAY_MAXIMIZED_MARGIN).max(200.), (vh - OVERLAY_MAXIMIZED_MARGIN).max(150.));
        }
        let max_w = (vw - OVERLAY_MARGIN).max(200.);
        let max_h = (vh - OVERLAY_MARGIN).max(150.);
        let (target_w, target_h) = match part {
            Part::SideBar if self.is_sidebar_welcome_overlay() => (SIDEBAR_WELCOME_MAX_WIDTH, SIDEBAR_WELCOME_MAX_HEIGHT),
            Part::SideBar => (SIDEBAR_MAX_WIDTH, SIDEBAR_MAX_HEIGHT),
            Part::Panel => (PANEL_MAX_WIDTH, PANEL_MAX_HEIGHT),
            Part::AuxiliaryBar => (AUXILIARY_MAX_WIDTH, AUXILIARY_MAX_HEIGHT),
            _ => (SIDEBAR_MAX_WIDTH, SIDEBAR_MAX_HEIGHT),
        };
        (target_w.min(max_w), target_h.min(max_h))
    }

    pub(super) fn floating_glass_surface(&self, radius: f32) -> impl IntoElement + use<> {
        let base = self.color("editorWidget.background");
        let glass = BLURS_BACKDROP && self.frosted_glass_enabled();
        let surface = if glass {
            color_mix(base, 0.80, gpui::transparent_black().into())
        } else {
            base
        };
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let radii = Corners::all(px(radius));
                match glass {
                    true => window.paint_backdrop_blur(bounds, radii, px(OVERLAY_BLUR_SIGMA), surface),
                    false => window.paint_quad(gpui::fill(bounds, surface).corner_radii(radii)),
                }
            },
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn floating_overlay_border(&self) -> Rgba {
        color_mix(self.color("foreground"), 0.15, gpui::transparent_black().into())
    }

    pub(super) fn floating_overlay_shadow() -> Vec<BoxShadow> {
        vec![BoxShadow { color: rgba(0x00000088).into(), offset: point(px(0.), px(20.)), blur_radius: px(28.), spread_radius: px(0.), inset: false }]
    }

    pub(super) fn floating_overlay_widget(&mut self, viewport: Size<Pixels>, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.floating_overlays_enabled() {
            return None;
        }
        let part = self.floating_overlays.active?;
        let (width, height) = self.floating_overlay_size(part, viewport);
        if part == Part::SideBar {
            self.layout_view_panes(height, cx);
        }
        let left = ((f32::from(viewport.width) - width) / 2.).max(0.).round();
        let top = ((f32::from(viewport.height) - height) / 2.).max(0.).round();
        let content = self.part_view(CachedPart::Grid(part), cx);
        let card = div()
            .id("floating-workbench-overlay-card")
            .debug_selector(move || match part {
                Part::SideBar => "floating-sidebar".into(),
                Part::Panel => "floating-terminal".into(),
                Part::AuxiliaryBar => "floating-secondary-sidebar".into(),
                _ => "floating-overlay".into(),
            })
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(OVERLAY_RADIUS))
            .border_1()
            .border_color(self.floating_overlay_border())
            .shadow(Self::floating_overlay_shadow())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.floating_glass_surface(OVERLAY_RADIUS - 1.))
            .child(div().flex_1().min_h_0().w_full().flex().child(content));
        let backdrop = div()
            .id("floating-workbench-overlay")
            .debug_selector(|| "floating-workbench-overlay".into())
            .absolute()
            .inset_0()
            .bg(rgba(0x00000038))
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(move |workbench, _, _, cx| workbench.set_part_hidden(part, true, cx)))
            .child(card);
        Some(backdrop.into_any_element())
    }

    pub(super) fn layout_floating_sidebar_panes(&mut self, cx: &mut Context<Self>) {
        let height = if self.is_sidebar_welcome_overlay() { SIDEBAR_WELCOME_MAX_HEIGHT } else { SIDEBAR_MAX_HEIGHT };
        self.layout_view_panes(height, cx);
    }

    pub(super) fn dismiss_floating_sidebar_after_open(&mut self, cx: &mut Context<Self>) {
        if self.floating_overlays_enabled() && self.floating_overlays.active == Some(Part::SideBar) {
            self.set_part_hidden(Part::SideBar, true, cx);
        }
    }

    pub(super) fn dismiss_floating_overlay_on_editor_focus(&mut self, cx: &mut Context<Self>) {
        if self.floating_overlays_enabled()
            && let Some(active) = self.floating_overlays.active
        {
            self.set_part_hidden(active, true, cx);
        }
    }

    pub(super) fn dismiss_floating_overlay_on_escape(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.floating_overlays_enabled() {
            return false;
        }
        match self.floating_overlays.active {
            Some(part @ (Part::SideBar | Part::AuxiliaryBar)) => {
                self.set_part_hidden(part, true, cx);
                true
            }
            _ => false,
        }
    }

    pub(super) fn defer_floating_panel_reveal(&self, part: Part, focus: bool) -> bool {
        self.floating_overlays_enabled() && part == Part::Panel && !focus && !self.is_part_visible(Part::Panel)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use config::registry::Registry;
    use config::service::Settings;
    use config::workspace::Workspace;
    use exthost::scan::scan_extension;
    use gpui::TestAppContext;

    use crate::host_sync::HostSync;
    use crate::languages::Languages;
    use crate::theme::load_theme;
    use crate::workbench::Workbench;
    use crate::workbench::layout::Part;

    #[gpui::test]
    fn floating_overlays_are_opt_in_mutually_exclusive_and_dismiss(cx: &mut TestAppContext) {
        let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
        let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
        let theme = load_theme(&[themes], "Dark Modern").unwrap();
        let dir = std::env::temp_dir().join(format!("rscode-floating-overlays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("User")).unwrap();
        std::fs::write(
            dir.join("User/settings.json"),
            r#"{"workbench.floatingOverlays": true, "window.vibrancy": true}"#,
        )
        .unwrap();
        let file = dir.join("hello.txt");
        std::fs::write(&file, "hello").unwrap();
        let settings = Arc::new(Mutex::new(Settings::load(Registry::with_extensions(&[]), dir.join("User"), None)));
        let (workbench, cx) = cx.add_window_view(|_, cx| {
            let mut workbench = Workbench::new(
                theme,
                app_root.clone(),
                Some(Workspace::folder(dir.clone())),
                Languages::new(&[]),
                settings.clone(),
                HostSync::new(std::sync::mpsc::channel().0),
                cx,
            );
            workbench.skip_dialogs = true;
            workbench
        });
        cx.run_until_parked();

        cx.update(|window, cx| {
            workbench.update(cx, |workbench, cx| {
                assert!(workbench.floating_overlays_enabled());
                assert!(workbench.theme.glass());
                assert!(!workbench.is_part_visible(Part::SideBar));
                assert!(!workbench.is_part_visible(Part::Panel));
                assert!(!workbench.is_part_visible(Part::AuxiliaryBar));
                assert!(workbench.defer_floating_panel_reveal(Part::Panel, false));
                assert!(!workbench.defer_floating_panel_reveal(Part::Panel, true));

                workbench.set_part_hidden(Part::SideBar, false, cx);
                assert!(workbench.is_part_visible(Part::SideBar));
                assert!(!workbench.is_part_visible(Part::Panel));

                workbench.set_part_hidden(Part::Panel, false, cx);
                assert!(!workbench.is_part_visible(Part::SideBar));
                assert!(workbench.is_part_visible(Part::Panel));
                assert!(!workbench.defer_floating_panel_reveal(Part::Panel, false));

                workbench.toggle_maximized_panel(cx);
                assert!(workbench.is_panel_maximized());
                assert!(workbench.is_part_visible(Part::Editor));
                assert!(!workbench.dismiss_floating_overlay_on_escape(cx));
                assert!(workbench.is_part_visible(Part::Panel));

                workbench.set_part_hidden(Part::AuxiliaryBar, false, cx);
                assert!(!workbench.is_part_visible(Part::Panel));
                assert!(workbench.is_part_visible(Part::AuxiliaryBar));
                assert!(workbench.dismiss_floating_overlay_on_escape(cx));
                assert!(!workbench.is_part_visible(Part::AuxiliaryBar));

                workbench.set_part_hidden(Part::SideBar, false, cx);
                workbench.open_explorer_file(file.clone(), true, window, cx);
                assert!(!workbench.is_part_visible(Part::SideBar));
            });
        });

        let _ = std::fs::remove_dir_all(&dir);
    }
}
