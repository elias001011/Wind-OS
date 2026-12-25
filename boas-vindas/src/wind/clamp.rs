//! Coluna com largura máxima, centralizada no espaço que houver. Em janela estreita, encolhe.

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene, gsk};
use std::cell::{Cell, RefCell};

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Clamp {
        pub child: RefCell<Option<gtk::Widget>>,
        pub most: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Clamp {
        const NAME: &'static str = "BoasVindasColuna";
        type Type = super::Clamp;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Clamp {
        fn dispose(&self) {
            if let Some(c) = self.child.take() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Clamp {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, o: gtk::Orientation, size: i32) -> (i32, i32, i32, i32) {
            let child = self.child.borrow();
            let Some(c) = &*child else { return (0, 0, -1, -1) };
            let most = self.most.get();
            if o == gtk::Orientation::Horizontal {
                let (min, natural, ..) = c.measure(o, -1);
                (min, natural.max(min).min(most.max(min)), -1, -1)
            } else {
                let width = if size < 0 { most } else { size.min(most) };
                let least = c.measure(gtk::Orientation::Horizontal, -1).0;
                let (min, natural, ..) = c.measure(o, width.max(least));
                (min, natural, -1, -1)
            }
        }

        fn size_allocate(&self, w: i32, h: i32, baseline: i32) {
            if let Some(c) = &*self.child.borrow() {
                let least = c.measure(gtk::Orientation::Horizontal, -1).0;
                let width = w.min(self.most.get()).max(least);
                let at = gsk::Transform::new().translate(&graphene::Point::new(((w - width) / 2).max(0) as f32, 0.0));
                c.allocate(width, h, baseline, Some(at));
            }
        }
    }
}

glib::wrapper! {
    pub struct Clamp(ObjectSubclass<imp::Clamp>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Clamp {
    pub fn new(child: &impl IsA<gtk::Widget>, most: i32) -> Self {
        let o: Self = glib::Object::new();
        o.imp().most.set(most);
        child.set_parent(&o);
        *o.imp().child.borrow_mut() = Some(child.clone().upcast());
        o
    }
}
