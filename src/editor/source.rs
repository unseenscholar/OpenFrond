use egui::{RichText, TextEdit, TextStyle, Ui};

pub fn show_source_editor(ui: &mut Ui, source: &mut String) -> bool {
    let mut changed = false;

    egui::ScrollArea::vertical()
        .id_salt("source_editor_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let line_count = source.lines().count().max(1);
                let mut gutter = String::with_capacity(line_count * 5);
                for n in 1..=line_count {
                    gutter.push_str(&format!("{:>4}\n", n));
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(gutter)
                            .monospace()
                            .color(ui.visuals().weak_text_color()),
                    )
                    .selectable(false),
                );
                ui.separator();

                let editor = TextEdit::multiline(source)
                    .font(TextStyle::Monospace)
                    .code_editor()
                    .desired_rows(38)
                    .lock_focus(true)
                    .desired_width(f32::INFINITY);

                if ui.add(editor).changed() {
                    changed = true;
                }
            });
        });

    changed
}
