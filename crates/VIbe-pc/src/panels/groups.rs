//! Where a setting stands on the menu, and what it is called there: the pages, groups and names of VIbe's F10, for what there is here. (What is in none
//! of them stands at the end of its page: [`super::leaves`].)
use VIbe_game::settings::{Setting, Target};

pub(super) struct Tab {
    pub(super) name: &'static str,
    pub(super) groups: &'static [Group],
}

pub(super) struct Group {
    pub(super) title: &'static str,
    /// The settings' keys, and their names (none: the one they have).
    pub(super) keys: &'static [(&'static str, &'static str)],
}

/// The page with the settings of the engine's own, and the group with which they begin.
pub(super) const ADVANCED: usize = 4;
pub(super) const OVERRIDES: &str = "Shadows and ray tracing";
/// The page with the keys.
pub(super) const KEYS: usize = 3;

pub(super) const TABS: [Tab; 5] = [
    Tab {
        name: "Graphics",
        groups: &[
            Group {
                title: "Image quality",
                keys: &[
                    ("upscaler", "Upscaling"),
                    ("upscaler_mode", "Upscaling mode"),
                    ("upscaler_sharpening", "Sharpness"),
                    ("upscaler_sharpener", "Sharpening filter"),
                    ("ray_reconstruction", "Ray Reconstruction"),
                ],
            },
            Group {
                title: "Smoothness and response",
                keys: &[
                    ("frame_generation", "Frame generation"),
                    ("frame_generator", "Frame generation type"),
                    ("reflex", "NVIDIA Reflex"),
                    ("frame_warp", "Reflex Frame Warp"),
                ],
            },
            Group {
                title: "Detail",
                keys: &[
                    ("texture_detail", "Texture quality"),
                    ("texture_sharpness", "Texture sharpness"),
                    ("sun_shadow_sharpness", "Sun shadow sharpness"),
                    ("full_reflections", "Full-detail reflections"),
                    ("bounced_light_detail", "Bounced light detail"),
                    ("draw_scale", "Draw distance"),
                    ("crowd_density", "Pedestrian density"),
                    ("traffic_density", "Traffic density"),
                ],
            },
            Group {
                title: "Effects",
                keys: &[
                    ("motion_blur", "Motion blur"),
                    ("depth_of_field", "Depth of field"),
                    ("vignette", "Vignette"),
                    ("aim_vignette", "Aim and speed vignette"),
                    ("dark_edges", "Dark screen edges"),
                    ("heat_haze", "Heat haze"),
                    // (Only Native 2.0 has these.)
                    ("distance_blur", "Distance blur"),
                    ("bloom", "Bloom"),
                    ("colour_grading", "Colour grading"),
                    ("mirage", "Mirages"),
                ],
            },
        ],
    },
    Tab {
        name: "Display",
        groups: &[
            Group {
                title: "Screen",
                keys: &[
                    ("display_mode", "Display mode"),
                    ("resolution", "Resolution"),
                    ("output_size", "Output size"),
                    ("frame_rate", "Frame rate limit"),
                    ("menu_120_fps", "Menus at 120 FPS"),
                    ("live_vsync", "V-Sync"),
                ],
            },
            Group {
                title: "Brightness and HDR",
                keys: &[
                    ("gamma", "Gamma"),
                    ("hdr", "HDR"),
                ],
            },
            Group {
                title: "Camera",
                keys: &[
                    ("field_of_view", "Field of view"),
                    ("first_person", "First-person view"),
                    ("first_person_fov", "First-person field of view"),
                ],
            },
            Group {
                title: "Overlays",
                keys: &[
                    ("panel_scale", "Performance overlay size"),
                    ("panel_side", "Performance overlay side"),
                ],
            },
        ],
    },
    Tab {
        name: "Controls",
        groups: &[
            Group {
                title: "Mouse",
                keys: &[
                    ("AimSensitivity", ""),
                    ("StickSensitivity", ""),
                    ("InvertY", ""),
                    ("WheelWeaponSwitch", ""),
                ],
            },
            Group {
                title: "Keyboard",
                keys: &[
                    ("SprintMode", ""),
                    ("NativeActions", ""),
                    ("AutoPadLayout", ""),
                    ("Prompts", ""),
                ],
            },
            Group {
                title: "Driving",
                keys: &[
                    ("KeyboardDriving", ""),
                    ("VehicleAutoCenter", ""),
                ],
            },
        ],
    },
    Tab {
        name: "Key bindings",
        groups: &[
            Group {
                title: "On foot",
                keys: &[
                    ("MoveUp", ""),
                    ("MoveDown", ""),
                    ("MoveLeft", ""),
                    ("MoveRight", ""),
                    ("A", ""),
                    ("X", ""),
                    ("LS", ""),
                    ("RS", ""),
                    ("Dive", ""),
                    ("Sprint", ""),
                ],
            },
            Group {
                title: "Combat",
                keys: &[
                    ("RT", ""),
                    ("LT", ""),
                    ("B", ""),
                    ("LB", ""),
                    ("RB", ""),
                    ("QuickThrow", ""),
                    ("SwitchShoulder", ""),
                    ("Focus", ""),
                ],
            },
            Group {
                title: "Vehicles",
                keys: &[
                    ("Y", ""),
                    ("Handbrake", ""),
                    ("Horn", ""),
                    ("Headlights", ""),
                    ("VehicleAim", ""),
                ],
            },
            Group {
                title: "Aircraft",
                keys: &[
                    ("AircraftYawLeft", ""),
                    ("AircraftYawRight", ""),
                    ("AircraftPitchForward", ""),
                    ("AircraftPitchBack", ""),
                    ("AircraftGear", ""),
                ],
            },
            Group {
                title: "Phone and menus",
                keys: &[
                    ("DpadRight", ""),
                    ("DpadUp", ""),
                    ("View", ""),
                    ("Menu", ""),
                    ("DpadDown", ""),
                    ("DpadLeft", ""),
                ],
            },
            Group {
                title: "Minigames",
                keys: &[
                    ("RightStickMouse", ""),
                    ("LookUp", ""),
                    ("LookDown", ""),
                    ("LookLeft", ""),
                    ("LookRight", ""),
                ],
            },
            Group {
                title: "Defaults",
                keys: &[
                    ("ResetDefaults", ""),
                ],
            },
        ],
    },
    Tab {
        name: "Advanced",
        groups: &[
            Group {
                title: "Rendering",
                keys: &[
                    ("scaling_mode", "Render scale"),
                    ("taa", "Temporal anti-aliasing"),
                    ("motion_blur_limit", "Motion blur limit"),
                    ("motion_blur_scale", "Motion blur strength"),
                    ("sync_interval", "Sync interval"),
                ],
            },
            Group {
                title: "Shadows and ray tracing",
                keys: &[
                    ("directional_shadow_quality", "Sun shadows"),
                    ("local_shadow_quality", "Local light shadows"),
                    ("rt_directional_shadows", "Ray-traced sun shadows"),
                    ("rt_local_shadows", "Ray-traced local shadows"),
                    ("rt_lod_light_shadows", "Ray-traced distant lights"),
                    ("rt_dynamic_shadows", "Ray-traced moving shadows"),
                    ("bvh_quality", "Ray-tracing detail"),
                    ("directional_screen_space_shadow_quality", "On-screen sun shadows"),
                    ("world_height_shadow_quality", "Terrain shadows"),
                    ("shadow_alpha_shadow_quality", "See-through shadows"),
                    ("shadow_alpha_tinted_shadows", "Tinted shadows"),
                    ("shadow_grass_shadows", "Grass shadows"),
                    ("shadow_long_shadows", "Long shadows"),
                    ("shadow_particle_shadows", "Particle shadows"),
                    ("shadow_soft_shadows", "Soft shadows"),
                ],
            },
            Group {
                title: "Lighting and fog",
                keys: &[
                    ("global_illumination_quality", "Global illumination"),
                    ("volumetrics_quality", "Fog and light shafts"),
                    ("lighting_quality", "Lighting"),
                    ("volumetrics_lighting_quality", "Fog lighting"),
                    // (Only Native 2.0 has it.)
                    ("volumetrics_raymarch_quality", "Fog detail"),
                    ("volumetrics_raymarch_resolution_unclamped", "Uncapped fog resolution"),
                    ("alpha_transmission", "Light through thin surfaces"),
                    ("subsurface_scatter_quality", "Light under the skin"),
                    ("lens_flares_screen_res_div_exponent", "Lens flare resolution"),
                    ("timecycle_quality", "Time of day"),
                ],
            },
            Group {
                title: "Water and reflections",
                keys: &[
                    ("water_quality", "Water"),
                    ("reflection_quality", "Reflections"),
                    ("mirror_quality", "Mirrors"),
                    ("water_lighting_quality", "Water lighting"),
                    ("water_reflection_res_x", "Water reflection width"),
                    ("water_reflection_res_y", "Water reflection height"),
                    ("water_reflection_ssr", "On-screen reflections on water"),
                    ("water_simulation_quality", "Water movement"),
                    ("water_surface_wave_sim_quality", "Surface waves"),
                    ("water_tessellation_quality", "Water surface detail"),
                    ("ssro_sample_count", "Reflection and shading samples"),
                ],
            },
            Group {
                title: "Textures and distance",
                keys: &[
                    ("grass_lod", "Grass distance"),
                    ("lod_scale", "Object distance"),
                    ("tex_lod_scale_global", "Texture distance"),
                    ("tex_lod_scale_mat_high", "High-detail material distance"),
                    ("tex_lod_scale_mat_med", "Medium-detail material distance"),
                    ("tex_lod_scale_mat_low", "Low-detail material distance"),
                    ("tex_lod_scale_buildings", "Building texture distance"),
                    ("tex_lod_scale_objects", "Object texture distance"),
                    ("tex_lod_scale_hd", "Detailed model texture distance"),
                    ("tex_lod_scale_orphan_hd", "Standalone model texture distance"),
                    ("tex_lod_scale_lod", "Distant model textures"),
                    ("tex_lod_scale_slod1", "Far model textures, level 1"),
                    ("tex_lod_scale_slod2", "Far model textures, level 2"),
                    ("tex_lod_scale_slod3", "Far model textures, level 3"),
                    ("tex_lod_scale_slod4", "Far model textures, level 4"),
                    ("texture_quality", "Engine texture quality"),
                    ("texture_streaming_quality", "Texture streaming"),
                    ("max_tex_upgrades_per_frame", "Texture upgrades per frame"),
                    ("manual_mip_bias", "Texture detail bias"),
                    ("decoration_resolution_shift", "Decoration texture resolution"),
                    ("small_cull_threshold", "Small object cutoff"),
                    ("imposter_quality", "Distant stand-ins"),
                    ("sharpen_intensity", "Engine sharpening"),
                ],
            },
            Group {
                title: "World, vehicles and people",
                keys: &[
                    ("particle_quality", "Particles"),
                    ("tree_quality", "Trees"),
                    ("vehicle_hd_count", "High-detail vehicles"),
                    ("vehicle_lod_bias", "Vehicle detail bias"),
                    ("vehicle_max_texture_quality", "Vehicle texture limit"),
                    ("damage_models_enabled", "Damage models"),
                    ("ped_max_texture_quality", "Character texture limit"),
                    ("ped_prop_max_texture_quality", "Accessory texture limit"),
                    ("weapon_max_texture_quality", "Weapon texture limit"),
                    ("hair_gpu_memory_budget", "Hair memory budget"),
                    ("hair_simulation_quality", "Hair movement"),
                    ("fur_display_quality", "Fur"),
                    ("tree_tessellation_enabled", "Extra tree geometry"),
                    ("tessellation", "Surface detail"),
                    ("pom_quality", "Surface depth"),
                    ("decal_quality", "Decals"),
                    ("deepsurface_quality", "Snow, mud and sand"),
                    ("map_msaa", "Smooth map edges"),
                    ("vrs_enabled", "Variable-rate shading"),
                    ("async_compute_enabled", "Asynchronous compute"),
                    ("transfer_queues_enabled", "Transfer queues"),
                    ("desired_fps", "Desired frame rate"),
                    ("graphics_quality_preset", "Engine graphics preset"),
                ],
            },
        ],
    },
];

/// Of these the values lie on a line.
const SLIDERS: &[&str] = &[
    "upscaler_sharpening",
    "draw_scale",
    "crowd_density",
    "traffic_density",
    "gamma",
    "first_person_fov",
    "panel_scale",
    "scaling_mode",
    "grass_lod",
    "lod_scale",
    "tex_lod_scale_global",
    "tex_lod_scale_mat_high",
    "tex_lod_scale_mat_med",
    "tex_lod_scale_mat_low",
    "tex_lod_scale_buildings",
    "tex_lod_scale_objects",
    "tex_lod_scale_hd",
    "tex_lod_scale_orphan_hd",
    "tex_lod_scale_lod",
    "tex_lod_scale_slod1",
    "tex_lod_scale_slod2",
    "tex_lod_scale_slod3",
    "tex_lod_scale_slod4",
    "sharpen_intensity",
    "vehicle_hd_count",
    "AimSensitivity",
    "StickSensitivity",
];

/// The larger the number of these, the less there is to see: they go the other way round.
const LESS: &[&str] = &[
    "texture_detail",
    "lens_flares_screen_res_div_exponent",
    "manual_mip_bias",
    "decoration_resolution_shift",
    "small_cull_threshold",
];

pub(super) fn is_slider(key: &str) -> bool {
    SLIDERS.contains(&key)
}

/// An option's choices in the order the menu goes through them, from the least to the most.
pub(super) fn order(of: &Setting) -> Vec<usize> {
    let mut order: Vec<usize> = (0..of.choices.len()).collect();
    order.sort_by(|&a, &b| of.choices[a].value.total_cmp(&of.choices[b].value));
    if LESS.contains(&of.key) {
        order.reverse();
    }
    // (All of the picture is its zero, before the parts of it.)
    if of.key == "scaling_mode" {
        order.rotate_left(1);
    }
    order
}

/// What the menu calls a choice of an option: the file's word for it, as VIbe's menu writes it.
pub(super) fn called(of: &Setting, choice: &str) -> String {
    match (of.target, choice) {
        (Target::UpscalerScale, "native") => return "Native (DLAA)".into(),
        (Target::Upscaler, "off") => return "TAAU".into(),
        (Target::Upscaler, "dlss") => return "DLSS".into(),
        (Target::OutputSize { .. }, size) => return size.replace('x', "\u{d7}"),
        (Target::FrameGenerator, "auto") => return "Automatic".into(),
        _ => {}
    }
    let number = choice.parse::<f64>().is_ok();
    match (of.key, choice) {
        ("first_person_fov" | "frame_warp_reach", _) if number => return format!("{choice}\u{b0}"),
        ("hdr_peak_brightness" | "hdr_paper_white", _) if number => return format!("{choice} nits"),
        ("texture_detail", "1 level down") => return "Half".into(),
        ("texture_detail", "2 levels down") => return "Quarter".into(),
        ("decoration_resolution_shift" | "lens_flares_screen_res_div_exponent", shift) => {
            let part = ["Full", "Half", "Quarter", "1/8", "1/16"];
            if let Some(name) = shift.parse::<usize>().ok().and_then(|shift| part.get(shift)) {
                return (*name).into();
            }
        }
        (_, "dlss" | "fsr" | "taa" | "rcas" | "cas" | "nis") => return choice.to_uppercase(),
        (_, "xess") => return "XeSS".into(),
        _ => {}
    }
    capital(choice)
}

pub(super) fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use VIbe_game::settings::{SECOND, SETTINGS};
    use VIbe_input::mnk;

    #[test]
    fn everything_has_one_place_and_a_name_that_fits() {
        let mut seen = std::collections::HashSet::new();
        for (page, tab) in TABS.iter().enumerate() {
            let mut names = std::collections::HashSet::new();
            for &(key, name) in tab.groups.iter().flat_map(|group| group.keys) {
                assert!(seen.insert(key), "{key} stands there twice");
                assert!(name.is_empty() || names.insert(name), "{name} is on {} twice", tab.name);
                assert!(name.chars().count() <= 34, "{name}");
                let option = SETTINGS.iter().chain(SECOND).any(|s| s.key == key);
                assert_eq!(option, page != 2 && page != KEYS, "{key}");
                assert!(option || super::super::controls::has(key) || mnk::CONTROLS.iter().any(|c| c.key == key) || key == "ResetDefaults", "{key}");
            }
        }
        for key in mnk::CONTROLS.iter().map(|c| c.key).chain(SETTINGS.iter().chain(SECOND).filter(|s| !s.ini_only()).map(|s| s.key)) {
            let elsewhere = ["neural_rendering", "neural_rendering_scale"].contains(&key);
            assert!(seen.contains(key) != elsewhere, "{key}");
        }
        assert!(TABS[ADVANCED].groups.iter().any(|group| group.title == OVERRIDES));
        assert!(SLIDERS.iter().chain(LESS).all(|key| seen.contains(key)));
    }

    #[test]
    fn every_choice_is_reached_and_more_is_to_the_right() {
        for of in SETTINGS.iter().chain(SECOND) {
            let mut order = order(of);
            order.sort_unstable();
            assert_eq!(order, (0..of.choices.len()).collect::<Vec<_>>(), "{}", of.key);
        }
        let names = |key: &str| {
            let of = SETTINGS.iter().find(|s| s.key == key).unwrap();
            order(of).into_iter().map(|i| called(of, of.choices[i].text)).collect::<Vec<_>>()
        };
        assert_eq!(names("texture_detail"), ["Quarter", "Half", "Full"]);
        assert_eq!((names("scaling_mode")[0].as_str(), names("scaling_mode").last().unwrap().as_str()), ("1/2", "1/1"));
        assert_eq!(names("full_reflections"), ["Off", "On"]);
        assert_eq!((names("upscaler_mode").first().unwrap().as_str(), names("upscaler_mode").last().unwrap().as_str()), ("Ultra performance", "Native (DLAA)"));
    }
}
