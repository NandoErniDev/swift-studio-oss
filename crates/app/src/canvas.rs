//! The device canvas: sizes, chrome (island, status bar, home indicator),
//! zoom and fit. Pure geometry plus a few GPUI elements; the app shell owns the
//! state and the handlers.

use std::sync::{Arc, Mutex};

use gpui::{
    div, linear_color_stop, linear_gradient, px, rgb, rgba, App, BoxShadow, Bounds, Div,
    InteractiveElement, ParentElement, Pixels, SharedString, StatefulInteractiveElement, Styled,
    Window,
};

use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Island {
    Dynamic,
    Notch,
    None,
}

#[derive(Clone, Copy, Debug)]
pub struct Device {
    pub id: &'static str,
    pub name: &'static str,
    /// Logical points, portrait.
    pub width: f32,
    pub height: f32,
    pub radius: f32,
    pub safe_top: f32,
    pub safe_bottom: f32,
    pub island: Island,
    pub home_indicator: bool,
    pub tablet: bool,
}

pub const DEVICES: &[Device] = &[
    Device {
        id: "se",
        name: "iPhone SE",
        width: 375.0,
        height: 667.0,
        radius: 20.0,
        safe_top: 20.0,
        safe_bottom: 0.0,
        island: Island::None,
        home_indicator: false,
        tablet: false,
    },
    Device {
        id: "mini",
        name: "iPhone 13 mini",
        width: 375.0,
        height: 812.0,
        radius: 44.0,
        safe_top: 50.0,
        safe_bottom: 34.0,
        island: Island::Notch,
        home_indicator: true,
        tablet: false,
    },
    Device {
        id: "15",
        name: "iPhone 15",
        width: 393.0,
        height: 852.0,
        // The display corner of an iPhone 15 (and 15 Pro), measured on a 3x
        // screenshot: 55 pt. It is the same value as `Device.displayCornerRadius`
        // in `PreviewCore/DeviceMetrics.swift`.
        radius: 55.0,
        safe_top: 59.0,
        safe_bottom: 34.0,
        island: Island::Dynamic,
        home_indicator: true,
        tablet: false,
    },
    Device {
        id: "16pro",
        name: "iPhone 16 Pro",
        width: 402.0,
        height: 874.0,
        radius: 52.0,
        safe_top: 62.0,
        safe_bottom: 34.0,
        island: Island::Dynamic,
        home_indicator: true,
        tablet: false,
    },
    Device {
        id: "16max",
        name: "iPhone 16 Pro Max",
        width: 440.0,
        height: 956.0,
        radius: 56.0,
        safe_top: 62.0,
        safe_bottom: 34.0,
        island: Island::Dynamic,
        home_indicator: true,
        tablet: false,
    },
    Device {
        id: "ipadmini",
        name: "iPad mini",
        width: 744.0,
        height: 1133.0,
        radius: 18.0,
        safe_top: 24.0,
        safe_bottom: 20.0,
        island: Island::None,
        home_indicator: true,
        tablet: true,
    },
    Device {
        id: "ipad11",
        name: "iPad Pro 11″",
        width: 834.0,
        height: 1194.0,
        radius: 20.0,
        safe_top: 24.0,
        safe_bottom: 20.0,
        island: Island::None,
        home_indicator: true,
        tablet: true,
    },
];

pub fn device_by_id(id: &str) -> Option<usize> {
    DEVICES.iter().position(|device| device.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    Fit,
    Fixed(f32),
}

#[derive(Clone, Debug)]
pub struct CanvasState {
    pub device: usize,
    pub landscape: bool,
    pub zoom: Zoom,
    /// Size of the area around the device, in points.
    pub available: (f32, f32),
}

impl CanvasState {
    pub fn device(&self) -> &'static Device {
        &DEVICES[self.device.min(DEVICES.len() - 1)]
    }

    /// Screen size in points for the current orientation.
    pub fn screen_points(&self) -> (f32, f32) {
        let device = self.device();
        if self.landscape {
            (device.height, device.width)
        } else {
            (device.width, device.height)
        }
    }

    /// Chrome inset at the top, in points.
    pub fn safe_top(&self) -> f32 {
        let device = self.device();
        if self.landscape {
            // Landscape phones keep a thin status bar and lose the island.
            if device.tablet {
                20.0
            } else {
                0.0
            }
        } else {
            device.safe_top
        }
    }

    /// Room for the home indicator. Smaller than the real inset on purpose:
    /// the preview sits in a frame, so it should not waste space.
    pub fn safe_bottom(&self) -> f32 {
        let device = self.device();
        if device.home_indicator {
            device.safe_bottom.min(21.0)
        } else {
            0.0
        }
    }

    pub fn zoom_factor(&self) -> f32 {
        let (width, height) = self.screen_points();
        match self.zoom {
            Zoom::Fixed(value) => value.clamp(0.2, 2.0),
            Zoom::Fit => {
                let (available_width, available_height) = self.available;
                if available_width < 10.0 || available_height < 10.0 {
                    return 1.0;
                }
                // The phone body is wider than the display: glass bezel, metal
                // rim, side buttons and the drop shadow need room too.
                let frame = if self.device().tablet { 18.0 } else { 30.0 };
                let factor = (available_width / (width + frame))
                    .min(available_height / (height + frame));
                factor.clamp(0.15, 1.6)
            }
        }
    }

    /// Screen size on screen, in points.
    pub fn screen_size(&self) -> (f32, f32) {
        let (width, height) = self.screen_points();
        let zoom = self.zoom_factor();
        (width * zoom, height * zoom)
    }

    pub fn zoom_label(&self) -> String {
        match self.zoom {
            Zoom::Fit => "Fit".to_string(),
            Zoom::Fixed(value) => format!("{:.0}%", value * 100.0),
        }
    }

    pub fn cycle_zoom(&mut self, up: bool) {
        let steps = [0.5, 0.75, 1.0, 1.25, 1.5];
        let current = self.zoom_factor();
        let next = if up {
            steps
                .iter()
                .find(|step| **step > current + 0.01)
                .copied()
                .unwrap_or(1.5)
        } else {
            steps
                .iter()
                .rev()
                .find(|step| **step < current - 0.01)
                .copied()
                .unwrap_or(0.5)
        };
        self.zoom = Zoom::Fixed(next);
    }
}

/// Small bar above the canvas: device, zoom, orientation.
pub fn toolbar(
    state: &CanvasState,
    theme: Theme,
    on_device: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_zoom: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_fit: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_rotate: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let button = |id: &'static str, label: String, theme: Theme| -> gpui::Stateful<Div> {
        div()
            .id(id)
            .px(px(7.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .text_size(px(10.5))
            .text_color(theme.dim)
            .hover(move |this| this.bg(theme.bg_current_line).text_color(theme.text))
            .child(SharedString::from(label))
    };

    div()
        .h(px(26.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap_1()
        .px(px(8.0))
        .bg(theme.bg)
        .text_size(px(10.5))
        .child(button("device-button", state.device().name.to_string(), theme).on_click(on_device))
        .child(div().flex_1())
        .child(button("zoom-out", "−".to_string(), theme).on_click(on_zoom))
        .child(
            div()
                .id("zoom-fit")
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .text_color(theme.dim)
                .hover(move |this| this.bg(theme.bg_current_line))
                .child(SharedString::from(state.zoom_label()))
                .on_click(on_fit),
        )
        .child(
            div()
                .id("rotate")
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .text_color(theme.dim)
                .hover(move |this| this.bg(theme.bg_current_line))
                .child(SharedString::from(if state.landscape { "↕" } else { "↔" }))
                .on_click(on_rotate),
        )
}

/// The iPhone body around the screen. The real SwiftUI view sits on top of the
/// screen rect; this element draws the titanium frame, the black glass bezel,
/// the side buttons, antenna lines and a soft shadow on the stage.
pub fn device_frame(
    state: &CanvasState,
    theme: Theme,
    recorder: Arc<Mutex<Option<Bounds<Pixels>>>>,
) -> Div {
    let device = state.device();
    let (screen_w, screen_h) = state.screen_size();
    let zoom = state.zoom_factor();
    let screen_radius = (device.radius * zoom).max(8.0);

    let screen = div()
        .id("screen")
        .w(px(screen_w))
        .h(px(screen_h))
        .flex_none()
        .rounded(px(screen_radius))
        .overflow_hidden()
        .bg(if theme.dark { rgb(0x000000) } else { rgb(0xffffff) })
        .child(
            gpui::canvas(
                move |bounds, _window, _cx| {
                    if let Ok(mut guard) = recorder.lock() {
                        *guard = Some(bounds);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        );

    if device.tablet {
        let glass = (5.5 * zoom).max(2.5);
        let rim = (1.8 * zoom).max(1.2);
        let bezel = glass + rim;
        let body_radius = screen_radius + bezel;
        let glass_panel = div()
            .flex_none()
            .rounded(px(screen_radius + glass))
            .p(px(glass))
            .bg(linear_gradient(
                135.0,
                linear_color_stop(rgb(0x1a1b1e), 0.0),
                linear_color_stop(rgb(0x030304), 1.0),
            ))
            .child(screen);
        let body = div()
            .flex_none()
            .rounded(px(body_radius))
            .p(px(rim))
            .bg(linear_gradient(
                135.0,
                linear_color_stop(rgb(0x9a9893), 0.0),
                linear_color_stop(rgb(0x3d3d42), 1.0),
            ))
            .border_1()
            .border_color(rgba(0xffffff38))
            .shadow(vec![
                BoxShadow::new(px(0.0), px(14.0 * zoom), rgba(0x000000a0).into())
                    .blur_radius(px(24.0 * zoom))
                    .spread_radius(px(1.0)),
            ])
            .child(glass_panel);
        return div().flex().items_center().justify_center().child(body);
    }

    // Measurements relative to the 393 pt display: a narrow titanium band, a
    // glossy black glass border and rounded corners that stay concentric.
    let rim = (2.3 * zoom).max(1.3);
    let glass = (8.8 * zoom).max(3.6);
    let bezel = rim + glass;
    let body_w = screen_w + 2.0 * bezel;
    let body_h = screen_h + 2.0 * bezel;
    let body_radius = screen_radius + bezel;
    let out = (2.8 * zoom).max(1.7);
    let pad = out + 1.0;

    let (metal_light, metal_mid, metal_dark) = if theme.dark {
        (rgb(0xd8d4cc), rgb(0x8d8b88), rgb(0x424247))
    } else {
        (rgb(0xb8b4ad), rgb(0x77767a), rgb(0x39393e))
    };

    let glass_panel = div()
        .flex_none()
        .rounded(px(screen_radius + glass))
        .p(px(glass))
        .bg(linear_gradient(
            140.0,
            linear_color_stop(rgb(0x1c1d20), 0.0),
            linear_color_stop(rgb(0x050506), 0.55),
        ))
        .border_1()
        .border_color(rgba(0xffffff1a))
        .shadow(vec![
            BoxShadow::new(px(0.0), px(0.0), rgba(0x000000d8).into())
                .blur_radius(px(1.4))
                .inset(),
        ])
        .child(screen);

    let mut wrapper = div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .p(px(pad));

    // Side buttons sit behind the body edge, as on a real phone.
    wrapper = wrapper
        .child(side_button(pad - out, pad + body_h * 0.158, out, 27.0 * zoom, metal_light, metal_dark))
        .child(side_button(pad - out, pad + body_h * 0.232, out, 52.0 * zoom, metal_light, metal_dark))
        .child(side_button(pad - out, pad + body_h * 0.322, out, 52.0 * zoom, metal_light, metal_dark))
        .child(side_button(
            pad + body_w,
            pad + body_h * 0.268,
            out,
            82.0 * zoom,
            metal_light,
            metal_dark,
        ));

    let body = div()
        .flex_none()
        .w(px(body_w))
        .h(px(body_h))
        .rounded(px(body_radius))
        .p(px(rim))
        .bg(linear_gradient(
            132.0,
            linear_color_stop(metal_light, 0.0),
            linear_color_stop(metal_mid, 0.47),
        ))
        .border_1()
        .border_color(rgba(0xffffff4d))
        .shadow(vec![
            // Soft shadow on the stage and a tight contact shadow.
            BoxShadow::new(px(0.0), px(18.0 * zoom), rgba(0x000000b0).into())
                .blur_radius(px(30.0 * zoom))
                .spread_radius(px(1.0 * zoom)),
            BoxShadow::new(px(0.0), px(4.0 * zoom), rgba(0x0000008c).into())
                .blur_radius(px(8.0 * zoom)),
            // Light catching the upper-left metal edge, dark on the lower right.
            BoxShadow::new(px(1.5), px(1.5), rgba(0xffffff8c).into())
                .blur_radius(px(1.2))
                .inset(),
            BoxShadow::new(px(-2.2), px(-2.2), rgba(0x101014b0).into())
                .blur_radius(px(4.0))
                .inset(),
            BoxShadow::new(px(-1.0), px(-1.0), rgba(0x000000b0).into())
                .blur_radius(px(3.0 * zoom))
                .spread_radius(px(2.0 * zoom))
                .inset(),
        ])
        .child(glass_panel);

    // Antenna bands: short matte breaks in the metal band, top and bottom.
    let band_h = (1.5 * zoom).max(1.0);
    let antenna = rgba(0x17171acc);
    let mut body_with_bands = body;
    let _ = &mut body_with_bands;
    wrapper = wrapper
        .child(body_with_bands)
        .child(div().absolute().left(px(pad)).top(px(pad + body_h * 0.104)).w(px(rim + 0.5)).h(px(band_h)).bg(antenna))
        .child(div().absolute().left(px(pad + body_w - rim - 0.5)).top(px(pad + body_h * 0.104)).w(px(rim + 0.5)).h(px(band_h)).bg(antenna))
        .child(div().absolute().left(px(pad)).top(px(pad + body_h * 0.898)).w(px(rim + 0.5)).h(px(band_h)).bg(antenna))
        .child(div().absolute().left(px(pad + body_w - rim - 0.5)).top(px(pad + body_h * 0.898)).w(px(rim + 0.5)).h(px(band_h)).bg(antenna));

    wrapper
}

fn side_button(
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    light: impl Into<gpui::Hsla>,
    dark: impl Into<gpui::Hsla>,
) -> Div {
    let light: gpui::Hsla = light.into();
    let dark: gpui::Hsla = dark.into();
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .h(px(height))
        .rounded(px(width * 0.42))
        .bg(linear_gradient(
            180.0,
            linear_color_stop(light, 0.0),
            linear_color_stop(dark, 1.0),
        ))
        .border_1()
        .border_color(rgba(0x00000066))
        .shadow(vec![BoxShadow::new(px(0.0), px(1.5), rgba(0x00000080).into())
            .blur_radius(px(2.0))])
}
