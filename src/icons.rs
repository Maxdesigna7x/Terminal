use gtk4::{self as gtk, prelude::*};

// Draw icons directly with Cairo so GTK never loads the system icon theme on startup.
pub fn icon(kind: &'static str, size: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(size)
        .content_height(size)
        .build();
    area.set_draw_func(move |area, c, w, h| {
        let s = size as f64 / 24.;
        c.translate((w - size) as f64 / 2., (h - size) as f64 / 2.);
        c.scale(s, s);
        let color = area.style_context().color();
        c.set_source_rgba(
            color.red() as f64,
            color.green() as f64,
            color.blue() as f64,
            color.alpha() as f64,
        );
        c.set_line_width(1.85);
        c.set_line_join(gtk::cairo::LineJoin::Round);
        c.set_line_cap(gtk::cairo::LineCap::Round);
        let path = |points: &[(i32, i32)]| {
            c.new_sub_path();
            for &(x, y) in points {
                c.line_to(x as f64, y as f64);
            }
            let _ = c.stroke();
        };
        match kind {
            "add" => {
                path(&[(12, 5), (12, 19)]);
                path(&[(5, 12), (19, 12)]);
            }
            "max" => {
                c.rectangle(6., 6., 12., 12.);
                let _ = c.stroke();
            }
            "min" => path(&[(5, 12), (19, 12)]),
            "close" => {
                path(&[(6, 6), (18, 18)]);
                path(&[(18, 6), (6, 18)]);
            }
            "close-mini" => {
                c.set_line_width(2.2);
                path(&[(7, 7), (17, 17)]);
                path(&[(17, 7), (7, 17)]);
            }
            _ => {}
        }
    });
    area
}

pub fn button(kind: &'static str, tip: &str) -> gtk::Button {
    let b = gtk::Button::builder()
        .tooltip_text(tip)
        .focus_on_click(false)
        .child(&icon(kind, 17))
        .build();
    b.update_property(&[gtk::accessible::Property::Label(tip)]);
    b
}
