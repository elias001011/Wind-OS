//! Ícones da Wind (WindDE, src/icon.rs), só os que este aplicativo usa, desenhados como traços direto no GTK.
//! Assim não dependem do tema instalado e seguem a cor do texto (CSS `color`).

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk};
use std::cell::{Cell, RefCell};

/// Desenho em uma grade de 24x24: `stroke` vira linha, `fill` vira área cheia.
fn named(name: &str) -> (&'static str, &'static str) {
    let shape = |stroke, fill| (stroke, fill);
    match name {
        "search" => shape("M17 10.75 A6.25 6.25 0 1 1 4.5 10.75 A6.25 6.25 0 1 1 17 10.75 Z M15.3 15.3 L20 20", ""),
        "down" => shape("M5.5 9.5 L12 16 L18.5 9.5", ""),
        "window" => shape(
            "M5.5 4.5 H18.5 Q20.5 4.5 20.5 6.5 V17.5 Q20.5 19.5 18.5 19.5 H5.5 Q3.5 19.5 3.5 17.5 V6.5 Q3.5 4.5 5.5 4.5 Z M3.5 9 H20.5",
            "",
        ),
        "close" => shape("M6.5 6.5 L17.5 17.5 M17.5 6.5 L6.5 17.5", ""),
        "play" => shape("M8.5 5.5 L18 12 L8.5 18.5 Z", "M8.5 5.5 L18 12 L8.5 18.5 Z"),
        "file" => shape(
            "M7.5 3.5 H13.5 L18.5 8.5 V19 A1.5 1.5 0 0 1 17 20.5 H7.5 A1.5 1.5 0 0 1 6 19 V5 A1.5 1.5 0 0 1 7.5 3.5 Z M13.5 3.5 V8.5 H18.5",
            "",
        ),
        "alert" => shape("M12 4 L20.8 19.5 H3.2 Z M12 9.8 V14 M12 16.7 V16.8", ""),
        "trash" => shape("M4.5 7 H19.5 M9.5 7 V4.5 H14.5 V7 M6.3 7 L7.3 19.8 H16.7 L17.7 7 M10.2 10.8 V16 M13.8 10.8 V16", ""),
        "folder" => shape(
            "M3.5 7 A1.5 1.5 0 0 1 5 5.5 H9.2 L11.4 8 H19 A1.5 1.5 0 0 1 20.5 9.5 V17 A1.5 1.5 0 0 1 19 18.5 H5 A1.5 1.5 0 0 1 3.5 17 Z",
            "",
        ),
        "info" => shape("M20.5 12 A8.5 8.5 0 1 1 3.5 12 A8.5 8.5 0 1 1 20.5 12 Z M12 11 V16.2 M12 7.8 V7.9", ""),
        "settings" => shape(
            "M4 7 H13 M17.6 7 H20 M4 17 H6.4 M11 17 H20 M17.6 7 A2.3 2.3 0 1 1 13 7 A2.3 2.3 0 1 1 17.6 7 Z M11 17 A2.3 2.3 0 1 1 6.4 17 A2.3 2.3 0 1 1 11 17 Z",
            "",
        ),
        "minus" => shape("M5.5 12 H18.5", ""),
        "square" => shape(
            "M7.5 6 H16.5 A1.5 1.5 0 0 1 18 7.5 V16.5 A1.5 1.5 0 0 1 16.5 18 H7.5 A1.5 1.5 0 0 1 6 16.5 V7.5 A1.5 1.5 0 0 1 7.5 6 Z",
            "",
        ),
        "plus" => shape("M12 5 V19 M5 12 H19", ""),
        "up-down" => shape("M7.5 9.5 L12 5 L16.5 9.5 M7.5 14.5 L12 19 L16.5 14.5", ""),
        "chip" => shape(
            "M7.5 6 H16.5 A1.5 1.5 0 0 1 18 7.5 V16.5 A1.5 1.5 0 0 1 16.5 18 H7.5 A1.5 1.5 0 0 1 6 16.5 V7.5 A1.5 1.5 0 0 1 7.5 6 Z M9.8 9.8 H14.2 V14.2 H9.8 Z M9.5 3 V6 M14.5 3 V6 M9.5 18 V21 M14.5 18 V21 M3 9.5 H6 M3 14.5 H6 M18 9.5 H21 M18 14.5 H21",
            "",
        ),
        "package" => shape("M12 3.3 L19.8 7.5 V16.5 L12 20.7 L4.2 16.5 V7.5 Z M4.4 7.6 L12 11.8 L19.6 7.6 M12 11.8 V20.5", ""),
        "app" => shape(
            "M6 4.5 H18 A1.5 1.5 0 0 1 19.5 6 V18 A1.5 1.5 0 0 1 18 19.5 H6 A1.5 1.5 0 0 1 4.5 18 V6 A1.5 1.5 0 0 1 6 4.5 Z M4.5 9 H19.5 M7.3 6.8 H7.4 M9.8 6.8 H9.9",
            "",
        ),
        "gamepad" => shape(
            "M8 7.5 H16 A5 5 0 0 1 20.9 11.6 L21.4 15 A2.6 2.6 0 0 1 17 17 L15.2 15 H8.8 L7 17 A2.6 2.6 0 0 1 2.6 15 L3.1 11.6 A5 5 0 0 1 8 7.5 Z M8.5 9.8 V12.6 M7.1 11.2 H9.9 M15.8 11.2 H15.9",
            "",
        ),
        "next" => shape("M9.5 5.5 L16 12 L9.5 18.5", ""),
        "back" => shape("M14.5 5.5 L8 12 L14.5 18.5", ""),
        "check" => shape("M5 12.5 L10 17.5 L19 7", ""),
        "lock" => shape("M6 11 H18 V20 H6 Z M8.5 11 V8 A3.5 3.5 0 0 1 15.5 8 V11", ""),
        "restart" => shape("M19.5 12 A7.5 7.5 0 1 1 17.3 6.7 L19.5 8.9 M19.5 4.5 V8.9 H15.1", ""),
        "globe" => shape(
            "M20.5 12 A8.5 8.5 0 1 1 3.5 12 A8.5 8.5 0 1 1 20.5 12 Z M3.5 12 H20.5 M12 3.5 C15 6.5 15 17.5 12 20.5 C9 17.5 9 6.5 12 3.5",
            "",
        ),
        "text" => shape("M6 7 H18 M6 12 H18 M6 17 H13", ""),
        "terminal" => shape("M5 7.5 L10 12 L5 16.5 M12.5 17 H19", ""),
        "shield" => shape("M12 3.5 L19 6.2 V11.5 C19 16 16 19.2 12 20.7 C8 19.2 5 16 5 11.5 V6.2 Z", ""),
        "bag" => shape("M5 8.5 H19 L18.2 19.5 H5.8 Z M8.5 8.5 V7.5 A3.5 3.5 0 0 1 15.5 7.5 V8.5", ""),
        "download" => shape("M12 4 V15 M7.5 10.8 L12 15.2 L16.5 10.8 M5 19.5 H19", ""),
        _ => ("", ""),
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Icon {
        pub stroke: RefCell<Option<gsk::Path>>,
        pub fill: RefCell<Option<gsk::Path>>,
        pub size: Cell<i32>,
        pub width: Cell<f32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Icon {
        const NAME: &'static str = "WindIcon";
        type Type = super::Icon;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Icon {}

    impl WidgetImpl for Icon {
        fn measure(&self, _o: gtk::Orientation, _for: i32) -> (i32, i32, i32, i32) {
            (self.size.get(), self.size.get(), -1, -1)
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let obj = self.obj();
            let size = self.size.get() as f32;
            let k = size / 24.0;
            let (dx, dy) = ((obj.width() as f32 - size) / 2.0, (obj.height() as f32 - size) / 2.0);
            let color = obj.color();
            s.save();
            s.translate(&graphene::Point::new(dx.round(), dy.round()));
            s.scale(k, k);
            if let Some(p) = &*self.fill.borrow() {
                s.append_fill(p, gsk::FillRule::Winding, &color);
            }
            let st = gsk::Stroke::new(self.width.get());
            st.set_line_cap(gsk::LineCap::Round);
            st.set_line_join(gsk::LineJoin::Round);
            if let Some(p) = &*self.stroke.borrow() {
                s.append_stroke(p, &st, &color);
            }
            s.restore();
        }
    }
}

glib::wrapper! {
    pub struct Icon(ObjectSubclass<imp::Icon>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Icon {
    pub fn new(name: &str, size: i32) -> Self {
        let o: Self = glib::Object::builder()
            .property("can-target", false)
            .property("valign", gtk::Align::Center)
            .property("halign", gtk::Align::Center)
            .build();
        o.imp().size.set(size);
        o.imp().width.set(1.8);
        o.set(name);
        o
    }

    pub fn set(&self, name: &str) {
        let (stroke, fill) = named(name);
        let parse = |d: &str| (!d.is_empty()).then(|| gsk::Path::parse(d).ok()).flatten();
        self.imp().stroke.replace(parse(stroke));
        self.imp().fill.replace(parse(fill));
        self.queue_draw();
    }
}
