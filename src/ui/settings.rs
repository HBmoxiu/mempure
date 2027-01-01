use crate::render::settings_paint::{NumericField, OpenDropdown, SettingsHit, SettingsTab};
use std::mem::size_of;
use std::time::Instant;
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::Graphics::Gdi::LOGFONTW;
use windows::Win32::UI::Controls::Dialogs::{
    ChooseColorW, ChooseFontW, CC_FULLOPEN, CC_RGBINIT, CF_INITTOLOGFONTSTRUCT, CF_NOSCRIPTSEL,
    CF_SCREENFONTS, CHOOSECOLORW, CHOOSEFONTW,
};

#[derive(Clone, Copy)]
pub struct TabTransition {
    pub from: SettingsTab,
    pub started_at: Instant,
    pub duration_ms: u64,
}

#[derive(Clone, Copy)]
pub struct DropdownTransition {
    pub dropdown: OpenDropdown,
    pub opening: bool,
    pub start_progress: f32,
    pub started_at: Instant,
    pub duration_ms: u64,
}

fn sample_dropdown_progress(a: &DropdownTransition) -> f32 {
    let t = (a.started_at.elapsed().as_secs_f32() / (a.duration_ms as f32 / 1000.0))
        .clamp(0.0, 1.0);
    if a.opening {
        let eased = 1.0 - (1.0 - t).powi(3);
        a.start_progress + (1.0 - a.start_progress) * eased
    } else {
        let eased = t * t;
        a.start_progress * (1.0 - eased)
    }
}

#[derive(Default)]
pub struct SettingsState {
    pub tab: SettingsTab,
    pub tab_anim: Option<TabTransition>,
    pub hover: Option<SettingsHit>,
    pub pressed: Option<SettingsHit>,
    pub focused: Option<SettingsHit>,
    pub focus_visible: bool,
    pub open_dropdown: Option<OpenDropdown>,
    pub dropdown_anim: Option<DropdownTransition>,
    pub editing_field: Option<NumericField>,
    pub edit_buffer: String,
    pub edit_select_all: bool,
}

impl SettingsState {
    pub fn clear_transient(&mut self) {
        self.tab_anim = None;
        self.hover = None;
        self.pressed = None;
        self.focused = None;
        self.focus_visible = false;
        self.open_dropdown = None;
        self.dropdown_anim = None;
        self.editing_field = None;
        self.edit_buffer.clear();
        self.edit_select_all = false;
    }

    pub fn switch_tab(&mut self, new_tab: SettingsTab) -> bool {
        if self.tab == new_tab {
            return false;
        }
        self.open_dropdown = None;
        self.dropdown_anim = None;
        self.tab_anim = Some(TabTransition {
            from: self.tab,
            started_at: Instant::now(),
            duration_ms: 190,
        });
        self.tab = new_tab;
        true
    }

    pub fn set_open_dropdown(&mut self, next: Option<OpenDropdown>) -> bool {
        if self.open_dropdown == next {
            return false;
        }
        let cur_p = if let Some(a) = self.dropdown_anim {
            sample_dropdown_progress(&a)
        } else if self.open_dropdown.is_some() {
            1.0
        } else {
            0.0
        };
        match next {
            Some(dd) => {
                let start_progress = if self.dropdown_anim.is_some_and(|a| a.dropdown == dd) {
                    cur_p
                } else {
                    0.0
                };
                self.dropdown_anim = Some(DropdownTransition {
                    dropdown: dd,
                    opening: true,
                    start_progress,
                    started_at: Instant::now(),
                    duration_ms: 150,
                });
            }
            None => {
                if let Some(old_dd) = self.open_dropdown {
                    let start_progress =
                        if self.dropdown_anim.is_some_and(|a| a.dropdown == old_dd) {
                            cur_p
                        } else {
                            1.0
                        };
                    self.dropdown_anim = Some(DropdownTransition {
                        dropdown: old_dd,
                        opening: false,
                        start_progress,
                        started_at: Instant::now(),
                        duration_ms: 110,
                    });
                }
            }
        }
        self.open_dropdown = next;
        true
    }

    pub fn sample_tab_anim(&mut self) -> Option<(SettingsTab, f32)> {
        let a = self.tab_anim?;
        let t = (a.started_at.elapsed().as_secs_f32() / (a.duration_ms as f32 / 1000.0))
            .clamp(0.0, 1.0);
        if t >= 1.0 {
            self.tab_anim = None;
            None
        } else {
            Some((a.from, t))
        }
    }

    pub fn sample_dropdown_anim(&mut self) -> Option<(OpenDropdown, f32)> {
        if let Some(a) = self.dropdown_anim {
            let t = (a.started_at.elapsed().as_secs_f32() / (a.duration_ms as f32 / 1000.0))
                .clamp(0.0, 1.0);
            if t >= 1.0 {
                self.dropdown_anim = None;
                self.open_dropdown.map(|d| (d, 1.0))
            } else {
                Some((a.dropdown, sample_dropdown_progress(&a)))
            }
        } else {
            self.open_dropdown.map(|d| (d, 1.0))
        }
    }

    pub fn has_active_anim(&self) -> bool {
        self.tab_anim.is_some() || self.dropdown_anim.is_some()
    }
}

pub fn pick_color_dialog(owner: HWND, initial_rgb: u32) -> Option<u32> {
    let r = (initial_rgb >> 16) & 0xFF;
    let g = (initial_rgb >> 8) & 0xFF;
    let b = initial_rgb & 0xFF;
    let mut custom_colors = [COLORREF(0x00FF_FFFF); 16];
    let mut cc = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        rgbResult: COLORREF((b << 16) | (g << 8) | r),
        lpCustColors: custom_colors.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    let ok = unsafe { ChooseColorW(&mut cc).as_bool() };
    if !ok {
        return None;
    }
    let out = cc.rgbResult.0;
    let out_r = out & 0xFF;
    let out_g = (out >> 8) & 0xFF;
    let out_b = (out >> 16) & 0xFF;
    Some((out_r << 16) | (out_g << 8) | out_b)
}

pub fn pick_font_dialog(
    owner: HWND,
    family: &str,
    size_px: u8,
    weight: u16,
) -> Option<(String, u8, u16)> {
    let mut lf = LOGFONTW {
        lfHeight: -(size_px as i32),
        lfWeight: weight as i32,
        ..Default::default()
    };
    for (i, ch) in family.encode_utf16().take(31).enumerate() {
        lf.lfFaceName[i] = ch;
    }
    let mut cf = CHOOSEFONTW {
        lStructSize: size_of::<CHOOSEFONTW>() as u32,
        hwndOwner: owner,
        lpLogFont: &mut lf,
        Flags: CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_NOSCRIPTSEL,
        ..Default::default()
    };
    let ok = unsafe { ChooseFontW(&mut cf).as_bool() };
    if !ok {
        return None;
    }
    let end = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
    let new_family = String::from_utf16_lossy(&lf.lfFaceName[..end]);
    let new_size = lf.lfHeight.unsigned_abs().clamp(6, 20) as u8;
    let new_weight = lf.lfWeight.clamp(100, 900) as u16;
    Some((new_family, new_size, new_weight))
}
