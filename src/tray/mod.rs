
use crate::client::HaClient;
use crate::models::AppState;
use std::sync::{Arc, Mutex};
use ksni::{Tray, MenuItem};
use slint::ComponentHandle;

pub struct HaTray {
    pub state: Arc<Mutex<AppState>>,
    pub client: Arc<HaClient>,
    pub window_weak: slint::Weak<crate::gui::AppWindow>,
    pub tray_entities: Option<Vec<String>>,
    pub rt_handle: tokio::runtime::Handle,
}

impl Tray for HaTray {
    fn id(&self) -> String {
        "haconnect_tray".into()
    }

    fn title(&self) -> String {
        "HaConnect".into()
    }

    fn activate(&mut self, x: i32, y: i32) {
        let window_weak = self.window_weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = window_weak.upgrade() {
                if x > 0 && y > 0 {
                    let size = w.window().size();
                    let win_w = size.width as i32;
                    let win_h = size.height as i32;
                    
                    
                    
                    
                    let target_y = if y > 500 {
                        (y - win_h).max(0)
                    } else {
                        y
                    };
                    
                    
                    let target_x = (x - win_w).max(0);
                    
                    w.window().set_position(slint::PhysicalPosition::new(target_x, target_y));
                }
                let _ = w.show();
            }
        });
    }

    fn icon_name(&self) -> String {
        "user-home".into() 
    }

    fn status(&self) -> ksni::Status {
        ksni::Status::Active 
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        use ksni::menu::*;
        
        let locked_state = self.state.lock().unwrap();
        let status = locked_state.connection_status.clone();
        
        let mut menu_items = vec![
            StandardItem {
                label: format!("Status: {}", status).into(),
                enabled: false,
                ..Default::default()
            }.into(),
            MenuItem::Separator,
        ];

        
        let toggleable_entities: Vec<crate::models::Entity> = if let Some(ref list) = self.tray_entities {
            list.iter()
                .filter_map(|id| locked_state.entities.iter().find(|e| &e.id == id).cloned())
                .collect()
        } else {
            locked_state.entities.iter()
                .filter(|e| e.entity_type == "light" || e.entity_type == "switch" || e.entity_type == "scene")
                .take(8)
                .cloned()
                .collect()
        };

        if toggleable_entities.is_empty() {
            menu_items.push(StandardItem {
                label: "No configured tray devices".into(),
                enabled: false,
                ..Default::default()
            }.into());
        } else {
            for entity in toggleable_entities {
                let id = entity.id.clone();
                let is_sensor = entity.entity_type == "sensor";
                let is_scene = entity.entity_type == "scene";
                
                let label = if is_sensor {
                    format!("{}: {}", entity.name, entity.state)
                } else if is_scene {
                    format!("✨ {}", entity.name)
                } else {
                    let icon = if entity.state == "on" { "💡" } else { "⚫" };
                    format!("{} {}", icon, entity.name)
                };

                menu_items.push(StandardItem {
                    label: label.into(),
                    activate: if is_sensor {
                        Box::new(|_| {})
                    } else {
                        Box::new(move |this: &mut Self| {
                            let client = Arc::clone(&this.client);
                            let entity_id = id.clone();
                            let rt = this.rt_handle.clone();
                            rt.spawn(async move {
                                if let Err(e) = client.post_toggle(&entity_id).await {
                                    eprintln!("[Tray Error] Failed to toggle {}: {}", entity_id, e);
                                }
                            });
                        })
                    },
                    ..Default::default()
                }.into());
            }
        }

        menu_items.push(MenuItem::Separator);

        
        menu_items.push(StandardItem {
            label: "Open Interface".into(),
            activate: Box::new(|this: &mut Self| {
                let window_weak = this.window_weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = window_weak.upgrade() {
                        let _ = w.show();
                    }
                });
            }),
            ..Default::default()
        }.into());

        
        menu_items.push(StandardItem {
            label: "Quit App".into(),
            activate: Box::new(|_| {
                std::process::exit(0);
            }),
            ..Default::default()
        }.into());

        menu_items
    }
}
