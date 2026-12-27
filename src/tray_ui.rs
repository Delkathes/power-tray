use anyhow::{Context, Result};
use tray_icon::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use windows::core::GUID;

use crate::power::{PowerPlan, format_guid};

pub const MENU_AUTOSTART: &str = "autostart";
pub const MENU_QUIT: &str = "quit";
const MENU_NO_PLANS: &str = "no-plans";
const PLAN_ID_PREFIX: &str = "plan:";
const TOOLTIP_PREFIX: &str = "Power plan: ";
const TOOLTIP_LIMIT: usize = 120;

pub struct PlanMenuItem {
    guid: GUID,
    item: CheckMenuItem,
}

pub struct TrayUi {
    pub menu: Menu,
    pub autostart_item: CheckMenuItem,
    plan_items: Vec<PlanMenuItem>,
}

impl TrayUi {
    pub fn build(plans: &[PowerPlan], active: Option<GUID>, autostart: bool) -> Result<Self> {
        let menu = Menu::new();
        let mut plan_items = Vec::with_capacity(plans.len());
        for plan in plans {
            let item = CheckMenuItem::with_id(
                plan_item_id(&plan.guid),
                menu_label(&plan.name),
                true,
                active == Some(plan.guid),
                None,
            );
            plan_items.push(PlanMenuItem {
                guid: plan.guid,
                item,
            });
        }

        let mut entries: Vec<&dyn IsMenuItem> = plan_items
            .iter()
            .map(|entry| &entry.item as &dyn IsMenuItem)
            .collect();
        let empty_item;
        if entries.is_empty() {
            empty_item = MenuItem::with_id(MENU_NO_PLANS, "No power plans available", false, None);
            entries.push(&empty_item);
        }
        let separator = PredefinedMenuItem::separator();
        let autostart_item =
            CheckMenuItem::with_id(MENU_AUTOSTART, "Start with Windows", true, autostart, None);
        let quit_item = MenuItem::with_id(MENU_QUIT, "Exit", true, None);
        entries.extend([&separator as &dyn IsMenuItem, &autostart_item, &quit_item]);
        menu.append_items(&entries).context("populate tray menu")?;

        Ok(Self {
            menu,
            autostart_item,
            plan_items,
        })
    }

    pub fn plan_for(&self, id: &str) -> Option<GUID> {
        self.plan_items
            .iter()
            .find(|entry| entry.item.id().as_ref() == id)
            .map(|entry| entry.guid)
    }

    pub fn set_active(&self, active: Option<GUID>) {
        for entry in &self.plan_items {
            entry.item.set_checked(active == Some(entry.guid));
        }
    }
}

pub fn tooltip(name: Option<&str>) -> String {
    let name = name
        .filter(|name| !name.is_empty())
        .unwrap_or("Unknown plan");
    let mut text = String::from(TOOLTIP_PREFIX);
    let mut units = TOOLTIP_PREFIX.len();
    for character in name.chars() {
        let width = character.len_utf16();
        if units + width > TOOLTIP_LIMIT {
            break;
        }
        text.push(character);
        units += width;
    }
    text
}

fn plan_item_id(guid: &GUID) -> String {
    format!("{PLAN_ID_PREFIX}{}", format_guid(guid))
}

fn menu_label(name: &str) -> String {
    name.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::{BALANCED, POWER_SAVER};

    #[test]
    fn builds_tooltip_from_plan_name() {
        assert_eq!(
            tooltip(Some("Utilisation normale")),
            "Power plan: Utilisation normale"
        );
        assert_eq!(tooltip(Some("")), "Power plan: Unknown plan");
        assert_eq!(tooltip(None), "Power plan: Unknown plan");
    }

    #[test]
    fn truncates_overlong_tooltip() {
        let long = "x".repeat(300);
        let text = tooltip(Some(&long));
        assert_eq!(text.encode_utf16().count(), TOOLTIP_LIMIT);
        assert!(text.starts_with("Power plan: xxx"));
    }

    #[test]
    fn truncates_tooltip_on_utf16_boundaries() {
        let long = "\u{1f50b}".repeat(200);
        let text = tooltip(Some(&long));
        assert_eq!(text.encode_utf16().count(), TOOLTIP_LIMIT);
        assert_eq!(text.chars().count(), "Power plan: ".len() + 54);
        assert!(text.starts_with("Power plan: \u{1f50b}"));
    }

    #[test]
    fn escapes_menu_mnemonics() {
        assert_eq!(menu_label("Power & Performance"), "Power && Performance");
        assert_eq!(menu_label("Balanced"), "Balanced");
    }

    #[test]
    fn plan_ids_are_stable_and_unique() {
        assert_eq!(
            plan_item_id(&POWER_SAVER),
            "plan:a1841308-3541-4fab-bc81-f71556f20b4a"
        );
        assert_eq!(
            plan_item_id(&BALANCED),
            "plan:381b4222-f694-41f0-9685-ff5bb260df2e"
        );
        assert_ne!(plan_item_id(&POWER_SAVER), plan_item_id(&BALANCED));
    }
}
