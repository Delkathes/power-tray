use std::mem::size_of;

use anyhow::{Result, bail};
use windows::Win32::Foundation::{
    ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, HLOCAL, LocalFree, WIN32_ERROR,
};
use windows::Win32::System::Power::{
    ACCESS_SCHEME, PowerEnumerate, PowerGetActiveScheme, PowerReadFriendlyName,
    PowerSetActiveScheme,
};
use windows::core::GUID;

pub const POWER_SAVER: GUID = GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a);
pub const BALANCED: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
pub const HIGH_PERFORMANCE: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Saver,
    Balanced,
    Performance,
}

impl Tier {
    pub const CYCLE: [Tier; 3] = [Tier::Saver, Tier::Balanced, Tier::Performance];

    pub fn from_guid(guid: &GUID) -> Option<Self> {
        if *guid == POWER_SAVER {
            Some(Self::Saver)
        } else if *guid == BALANCED {
            Some(Self::Balanced)
        } else if *guid == HIGH_PERFORMANCE {
            Some(Self::Performance)
        } else {
            None
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Saver => 0,
            Self::Balanced => 1,
            Self::Performance => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerPlan {
    pub guid: GUID,
    pub name: String,
    pub tier: Option<Tier>,
}

pub fn enumerate() -> Result<Vec<PowerPlan>> {
    let mut plans: Vec<PowerPlan> = enumerate_guids()?
        .into_iter()
        .map(|guid| {
            let name = friendly_name(&guid)
                .ok()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format_guid(&guid));
            PowerPlan {
                guid,
                name,
                tier: Tier::from_guid(&guid),
            }
        })
        .collect();
    plans.sort_by_cached_key(|plan| {
        (
            plan.tier.map_or(u8::MAX, Tier::rank),
            plan.name.to_lowercase(),
        )
    });
    Ok(plans)
}

pub fn active() -> Result<GUID> {
    let mut pointer: *mut GUID = std::ptr::null_mut();
    let status = unsafe { PowerGetActiveScheme(None, &mut pointer) };
    check(status, "PowerGetActiveScheme")?;
    if pointer.is_null() {
        bail!("PowerGetActiveScheme returned a null pointer");
    }
    let guid = unsafe { *pointer };
    let _ = unsafe { LocalFree(Some(HLOCAL(pointer.cast()))) };
    Ok(guid)
}

pub fn set_active(guid: &GUID) -> Result<()> {
    let status = unsafe { PowerSetActiveScheme(None, Some(guid)) };
    check(status, "PowerSetActiveScheme")
}

pub fn cycle_target(plans: &[PowerPlan], active: Option<GUID>) -> Option<GUID> {
    let cycle: Vec<GUID> = Tier::CYCLE
        .iter()
        .filter_map(|tier| {
            plans
                .iter()
                .find(|plan| plan.tier == Some(*tier))
                .map(|plan| plan.guid)
        })
        .collect();
    if cycle.is_empty() {
        return None;
    }
    let next = match active.and_then(|current| cycle.iter().position(|guid| *guid == current)) {
        Some(index) => (index + 1) % cycle.len(),
        None => 0,
    };
    let target = cycle[next];
    (Some(target) != active).then_some(target)
}

pub fn format_guid(guid: &GUID) -> String {
    let tail = guid.data4;
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.data1,
        guid.data2,
        guid.data3,
        tail[0],
        tail[1],
        tail[2],
        tail[3],
        tail[4],
        tail[5],
        tail[6],
        tail[7]
    )
}

fn enumerate_guids() -> Result<Vec<GUID>> {
    let mut guids = Vec::new();
    for index in 0u32.. {
        let mut guid = GUID::zeroed();
        let mut size = size_of::<GUID>() as u32;
        let status = unsafe {
            PowerEnumerate(
                None,
                None,
                None,
                ACCESS_SCHEME,
                index,
                Some((&mut guid as *mut GUID).cast()),
                &mut size,
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        check(status, "PowerEnumerate")?;
        if size as usize != size_of::<GUID>() {
            bail!("PowerEnumerate returned a {size}-byte GUID at index {index}");
        }
        guids.push(guid);
    }
    Ok(guids)
}

fn friendly_name(guid: &GUID) -> Result<String> {
    let mut size = 0u32;
    let status = unsafe { PowerReadFriendlyName(None, Some(guid), None, None, None, &mut size) };
    if status != ERROR_MORE_DATA && status.0 != 0 {
        bail!(
            "PowerReadFriendlyName size query failed with Windows error {}",
            status.0
        );
    }
    if size == 0 {
        return Ok(String::new());
    }
    let mut buffer = vec![0u8; size as usize];
    let status = unsafe {
        PowerReadFriendlyName(
            None,
            Some(guid),
            None,
            None,
            Some(buffer.as_mut_ptr()),
            &mut size,
        )
    };
    check(status, "PowerReadFriendlyName")?;
    let length = (size as usize).min(buffer.len()) / 2;
    let units: Vec<u16> = buffer[..length * 2]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    Ok(String::from_utf16_lossy(&units[..end]).trim().to_string())
}

fn check(status: WIN32_ERROR, call: &str) -> Result<()> {
    if status.0 == 0 {
        Ok(())
    } else {
        bail!("{call} failed with Windows error {}", status.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(guid: GUID) -> PowerPlan {
        PowerPlan {
            guid,
            name: format_guid(&guid),
            tier: Tier::from_guid(&guid),
        }
    }

    fn custom_plan(id: u128) -> PowerPlan {
        plan(GUID::from_u128(id))
    }

    #[test]
    fn maps_standard_guids_to_tiers() {
        assert_eq!(Tier::from_guid(&POWER_SAVER), Some(Tier::Saver));
        assert_eq!(Tier::from_guid(&BALANCED), Some(Tier::Balanced));
        assert_eq!(Tier::from_guid(&HIGH_PERFORMANCE), Some(Tier::Performance));
        assert_eq!(Tier::from_guid(&GUID::from_u128(1)), None);
    }

    #[test]
    fn formats_guid_in_canonical_form() {
        assert_eq!(
            format_guid(&POWER_SAVER),
            "a1841308-3541-4fab-bc81-f71556f20b4a"
        );
        assert_eq!(
            format_guid(&BALANCED),
            "381b4222-f694-41f0-9685-ff5bb260df2e"
        );
        assert_eq!(
            format_guid(&HIGH_PERFORMANCE),
            "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"
        );
    }

    #[test]
    fn cycles_through_saver_balanced_performance() {
        let plans = vec![plan(POWER_SAVER), plan(BALANCED), plan(HIGH_PERFORMANCE)];
        assert_eq!(cycle_target(&plans, Some(POWER_SAVER)), Some(BALANCED));
        assert_eq!(cycle_target(&plans, Some(BALANCED)), Some(HIGH_PERFORMANCE));
        assert_eq!(
            cycle_target(&plans, Some(HIGH_PERFORMANCE)),
            Some(POWER_SAVER)
        );
    }

    #[test]
    fn cycle_is_independent_of_plan_order() {
        let plans = vec![plan(HIGH_PERFORMANCE), plan(POWER_SAVER), plan(BALANCED)];
        assert_eq!(cycle_target(&plans, Some(POWER_SAVER)), Some(BALANCED));
        assert_eq!(
            cycle_target(&plans, Some(HIGH_PERFORMANCE)),
            Some(POWER_SAVER)
        );
    }

    #[test]
    fn cycle_starts_at_saver_from_unknown_active_plan() {
        let custom = custom_plan(7);
        let plans = vec![
            plan(POWER_SAVER),
            plan(BALANCED),
            plan(HIGH_PERFORMANCE),
            custom.clone(),
        ];
        assert_eq!(cycle_target(&plans, Some(custom.guid)), Some(POWER_SAVER));
        assert_eq!(cycle_target(&plans, None), Some(POWER_SAVER));
    }

    #[test]
    fn cycle_skips_missing_standard_plans() {
        let plans = vec![plan(POWER_SAVER), plan(HIGH_PERFORMANCE)];
        assert_eq!(
            cycle_target(&plans, Some(POWER_SAVER)),
            Some(HIGH_PERFORMANCE)
        );
        assert_eq!(
            cycle_target(&plans, Some(HIGH_PERFORMANCE)),
            Some(POWER_SAVER)
        );
    }

    #[test]
    fn cycle_ignores_plans_without_a_standard_tier() {
        let plans = vec![custom_plan(3), custom_plan(9)];
        assert_eq!(cycle_target(&plans, Some(plans[0].guid)), None);
    }

    #[test]
    fn cycle_returns_none_when_only_target_is_active() {
        let plans = vec![plan(POWER_SAVER)];
        assert_eq!(cycle_target(&plans, Some(POWER_SAVER)), None);
        assert_eq!(
            cycle_target(&plans, Some(custom_plan(5).guid)),
            Some(POWER_SAVER)
        );
    }

    #[test]
    #[ignore = "changes the active Windows power plan and restores it afterwards"]
    fn system_roundtrip() -> Result<()> {
        struct Restore(GUID);
        impl Drop for Restore {
            fn drop(&mut self) {
                let _ = set_active(&self.0);
            }
        }

        let original = active()?;
        let _restore = Restore(original);
        let plans = enumerate()?;
        let standard: Vec<&PowerPlan> = plans.iter().filter(|plan| plan.tier.is_some()).collect();
        assert!(!standard.is_empty(), "no standard power plans found");

        for plan in &standard {
            set_active(&plan.guid)?;
            assert_eq!(active()?, plan.guid, "failed to activate {}", plan.name);
        }

        let mut current = original;
        for _ in 0..standard.len() {
            current = cycle_target(&plans, Some(current)).expect("cycle target");
            set_active(&current)?;
            assert_eq!(active()?, current);
        }

        set_active(&original)?;
        assert_eq!(active()?, original);
        Ok(())
    }
}
