//! The plugin window: a lyrics box, the syllable that plays next, and the knobs.

use nih_plug::prelude::*;
use nih_plug_egui::egui::{self, Color32, FontId, RichText};
use nih_plug_egui::{create_egui_editor, widgets::ParamSlider};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::{Shared, ZackParams};

const CASE: Color32 = Color32::from_rgb(0xd3, 0xcc, 0xbb);
const INK: Color32 = Color32::from_rgb(0x26, 0x22, 0x1c);
const SOFT: Color32 = Color32::from_rgb(0x5a, 0x53, 0x47);
const SCREEN: Color32 = Color32::from_rgb(0x37, 0x2f, 0x9e);
const SCREEN_TEXT: Color32 = Color32::from_rgb(0xc6, 0xc0, 0xff);
const SIGNAL: Color32 = Color32::from_rgb(0xc9, 0x3f, 0x28);

struct State {
    text: String,
}

pub fn create(params: Arc<ZackParams>, shared: Arc<Shared>) -> Option<Box<dyn Editor>> {
    let start = params.lyrics.read().map(|l| l.clone()).unwrap_or_default();
    create_egui_editor(
        params.editor_state.clone(),
        State { text: start },
        |ctx, _| {
            let mut style = (*ctx.style()).clone();
            style.visuals = egui::Visuals::light();
            style.visuals.panel_fill = CASE;
            style.visuals.override_text_color = Some(INK);
            ctx.set_style(style);
        },
        move |ctx, setter, state| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("ZACK").font(FontId::monospace(30.0)).color(INK));
                    ui.label(RichText::new("speech synthesizer").monospace().color(SOFT));
                });
                ui.add_space(6.0);

                ui.label(RichText::new("LYRICS").monospace().strong().color(SOFT));
                ui.label(
                    RichText::new("Each note sings the next syllable. Split words with hyphens (ro-bot); [HH EH1 L OW] for exact sounds.")
                        .small()
                        .color(SOFT),
                );
                egui::Frame::new().fill(SCREEN).inner_margin(8.0).corner_radius(6.0).show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(&mut state.text)
                        .font(FontId::monospace(16.0))
                        .text_color(SCREEN_TEXT)
                        .frame(false)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY);
                    if ui.add(edit).changed() {
                        if let Ok(mut l) = params.lyrics.write() {
                            *l = state.text.clone();
                        }
                    }
                });

                // where the lyrics are up to
                let next = shared.next.load(Ordering::Relaxed);
                let count = shared.count.load(Ordering::Relaxed).max(1);
                let words = shared.words.lock().map(|w| w.clone()).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Next:").color(SOFT));
                    for (i, w) in words.iter().enumerate() {
                        let t = RichText::new(w).monospace();
                        ui.label(if i == next % count { t.color(Color32::WHITE).background_color(SIGNAL) } else { t.color(SOFT) });
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Start over").clicked() {
                        shared.restart.store(true, Ordering::Relaxed);
                    }
                    ui.label(RichText::new("Lyrics also start over when the song plays from a stop.").small().color(SOFT));
                });
                if let Ok(p) = shared.problems.lock() {
                    for msg in p.iter().take(3) {
                        ui.label(RichText::new(format!("Skipped {msg}")).color(SIGNAL));
                    }
                }

                ui.add_space(8.0);
                ui.separator();
                egui::Grid::new("knobs").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                    let row = |ui: &mut egui::Ui, label: &str, w: &dyn Fn(&mut egui::Ui)| {
                        ui.label(label);
                        w(ui);
                        ui.end_row();
                    };
                    row(ui, "Mouth", &|ui| { ui.add(ParamSlider::for_param(&params.mouth, setter).with_width(260.0)); });
                    row(ui, "Throat", &|ui| { ui.add(ParamSlider::for_param(&params.throat, setter).with_width(260.0)); });
                    row(ui, "Consonant speed", &|ui| { ui.add(ParamSlider::for_param(&params.speed, setter).with_width(260.0)); });
                    row(ui, "Bits", &|ui| { ui.add(ParamSlider::for_param(&params.bits, setter).with_width(260.0)); });
                    row(ui, "Sample hold", &|ui| { ui.add(ParamSlider::for_param(&params.downsample, setter).with_width(260.0)); });
                    row(ui, "Vibrato", &|ui| { ui.add(ParamSlider::for_param(&params.vibrato, setter).with_width(260.0)); });
                    row(ui, "Vibrato speed", &|ui| { ui.add(ParamSlider::for_param(&params.vibrato_rate, setter).with_width(260.0)); });
                    row(ui, "Glide", &|ui| { ui.add(ParamSlider::for_param(&params.glide, setter).with_width(260.0)); });
                    row(ui, "Bend range", &|ui| { ui.add(ParamSlider::for_param(&params.bend_range, setter).with_width(260.0)); });
                    row(ui, "Volume", &|ui| { ui.add(ParamSlider::for_param(&params.volume, setter).with_width(260.0)); });
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Mod wheel adds vibrato. Overlapping notes slide when Glide is up.").small().color(SOFT));
            });
        },
    )
}
