//! Evening (M20). From late in the working day the light goes, warm at
//! closing and blue by the end of overtime. The port's own lamps come on as it
//! does: the street lamps, the pump's, the one over the shed door, each
//! crane's cab, and the lantern you carry. Floodlights, once built, stand on
//! masts along the pier, the quay and the berths, light the ground round them,
//! and let work go on longer after closing (`World::overtime`).

use engine::prelude::*;

use crate::day::Day;
use crate::layout::{PUMP, SHED};
use crate::scene::pal;
use crate::{World, layout, terminal_scene, vehicles};

/// How dark it is: 0 in the day, rising from the dusk's share of the day to
/// a half at closing, and on to 1 at the end of overtime.
pub fn dark(world: &World) -> f32 {
    let t = &world.tuning;
    let len = Day::length(t) as f32;
    let clock = world.day.clock as f32;
    if clock <= len {
        let from = t.dusk.from.clamp(0.0, 0.99) * len;
        if clock <= from { 0.0 } else { 0.5 * (clock - from) / (len - from) }
    } else {
        let over = world.overtime().max(1) as f32;
        (0.5 + 0.5 * (clock - len) / over).min(1.0)
    }
}

/// The light where no lamp reaches, for a darkness from `dark`: white in the
/// day, the dusk's color at a half, the night's at 1.
pub fn ambient(dark: f32, world: &World) -> Color {
    let t = &world.tuning.dusk;
    if dark <= 0.5 {
        mix(Color::WHITE, t.dusk_color, dark * 2.0)
    } else {
        mix(t.dusk_color, t.night_color, (dark - 0.5) * 2.0)
    }
}

fn mix(a: Color, b: Color, s: f32) -> Color {
    let s = s.clamp(0.0, 1.0);
    let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * s).round() as u8;
    Color::rgb(c(a.r, b.r), c(a.g, b.g), c(a.b, b.b))
}

/// Where the floodlights' masts stand, for what is built: two on the pier,
/// two on the small quay, three on the box berth's apron, and three more on
/// the east berth's.
pub fn masts(world: &World) -> Vec<Vec2> {
    let mut at = vec![vec2(60.0, 113.0), vec2(280.0, 113.0)];
    if world.port.quay_open() {
        at.extend([vec2(350.0, 113.0), vec2(620.0, 113.0)]);
    }
    if world.port.terminal_open() {
        at.extend([vec2(700.0, 120.0), vec2(810.0, 120.0), vec2(920.0, 120.0)]);
        if world.port.east_open() {
            let dx = layout::east::DX;
            at.extend([vec2(700.0 + dx, 120.0), vec2(810.0 + dx, 120.0), vec2(920.0 + dx, 120.0)]);
        }
    }
    at
}

/// The masts themselves, drawn with the ground's fixtures once floodlights
/// are built: a dark foot, a pole, and a lamp head that glows after dusk.
pub fn draw_masts(world: &World, d: &mut DrawList) {
    if !world.port.floodlights() {
        return;
    }
    let lit = dark(world) > 0.0;
    for (i, foot) in masts(world).into_iter().enumerate() {
        let id = i as u32;
        d.rect(Rect::new(foot.x - 2.0, foot.y - 1.0, 4.0, 3.0), pal::IRON_DARK).tag("mast", id);
        d.rect(Rect::new(foot.x - 0.5, foot.y - 12.0, 1.0, 11.0), pal::IRON).tag("mast", id);
        let head = if lit { pal::YELLOW } else { pal::IRON_LIT };
        d.rect(Rect::new(foot.x - 2.0, foot.y - 14.0, 4.0, 2.0), head).tag("mast_head", id);
    }
}

/// Where the vessels' lights are: a masthead light on each boat, coaster and
/// tug, and a light on the bridge and one at the bow of each box ship, at
/// either berth or on the channel.
pub fn vessel_lights(world: &World) -> Vec<Vec2> {
    let mut at: Vec<Vec2> = world.boats.iter().map(|b| b.pos + vec2(0.0, -3.0)).collect();
    at.extend(world.quay.coasters.iter().map(|c| c.pos + vec2(0.0, -4.0)));
    for (t, dx) in [(&world.terminal, 0.0), (&world.east, layout::east::DX)] {
        for f in &t.feeders {
            let (sin, cos) = trig::sin_cos(f.heading);
            let along = vec2(cos, sin) * if f.class.big() { -1.0 } else { 1.0 };
            let half = f.class.half().x;
            let pos = f.pos + vec2(dx, 0.0);
            at.push(pos - along * (half - 14.0));
            at.push(pos + along * (half - 6.0));
        }
        if world.port.panamax() {
            at.push(t.tug.pos + vec2(dx, -2.0));
        }
    }
    at
}

/// The light layer over the world, once the light starts to go. Drawn after
/// everything in the world and before the HUD, which stays unlit.
pub fn draw(world: &World, d: &mut DrawList) {
    let dark = dark(world);
    if dark <= 0.0 {
        return;
    }
    let t = &world.tuning.dusk;
    d.lights(ambient(dark, world));
    // The lamps grow as it gets dark, so they come up rather than switch on.
    let grow = (dark * 2.0).min(1.0);
    let lamp = |d: &mut DrawList, at: Vec2, radius: f32, color: Color, tag: &'static str, id: u32| {
        d.light(at, radius * grow, color).bands(4).dither().tag(tag, id);
    };
    // The street lamps on the pier, and the one on the small quay.
    let mut posts = vec![vec2(105.0, 109.0), vec2(221.0, 109.0)];
    if world.port.quay_open() {
        posts.push(vec2(395.0, 109.0));
    }
    for (i, head) in posts.into_iter().enumerate() {
        lamp(d, head, t.lamp_radius, t.lamp_color, "street_lamp", i as u32);
    }
    lamp(d, PUMP, t.lamp_radius, t.lamp_color, "lamp", 0);
    lamp(d, vec2(SHED.x + SHED.w / 2.0, SHED.y + SHED.h), t.lamp_radius, t.lamp_color, "lamp", 1);
    if world.port.terminal_open() {
        lamp(d, terminal_scene::cab(world), t.lamp_radius, t.lamp_color, "lamp", 2);
        if world.port.east_open() {
            let east = vec2(world.east.crane.x + 8.0 + layout::east::DX, terminal_scene::CAB_Y + 4.0);
            lamp(d, east, t.lamp_radius, t.lamp_color, "lamp", 3);
        }
    }
    if world.port.quay_open() && crate::quay_scene::flashing(world.frame) {
        // The harbour light's green flash on the breakwater's head.
        let head = crate::quay_scene::HARBOUR_LIGHT - vec2(0.0, 12.0);
        lamp(d, head, t.ship_radius, crate::scene::pal::GREEN_LIT, "harbour_glow", 0);
    }
    // The lighthouse's beam, going round over the channel.
    if let Some(lens) = crate::deep_scene::lighthouse(world) {
        let turn = (world.frame % crate::deep_scene::LENS) as f32 / crate::deep_scene::LENS as f32;
        let way = std::f32::consts::TAU * turn + std::f32::consts::FRAC_PI_2;
        for back in [0.0, std::f32::consts::PI] {
            d.light(lens, 170.0 * grow, t.lamp_color).bands(4).dither().cone(way + back, 0.16).tag("lighthouse_beam", 0);
        }
    }
    // A fire lights the yard round it, and flickers.
    for (term, dx) in [(&world.terminal, 0.0), (&world.east, layout::east::DX)] {
        if term.fire.is_some()
            && let Some(at) = crate::fire::burning_at(term)
        {
            let flick = 1.0 + 0.08 * trig::sin(world.frame as f32 * 0.31) + 0.05 * trig::sin(world.frame as f32 * 0.77);
            lamp(d, at + vec2(dx, -6.0), 46.0 * flick, pal::VEST, "fire_glow", 0);
        }
    }
    lamp(d, world.focus(), t.lantern_radius, t.lamp_color, "lantern", 0);
    // Each running vehicle's headlights ahead of it, and the yard machines'
    // beacons as they flash.
    for (i, l) in vehicles::lamps(world).into_iter().enumerate() {
        let id = i as u32;
        match l.toward {
            Some(way) => {
                d.light(l.at, vehicles::HEADLIGHT * grow, t.lamp_color).bands(4).dither().cone(way, 0.45).tag("headlight", id);
            }
            None => {
                d.light(l.at, vehicles::BEACON_GLOW * grow, pal::VEST).bands(3).tag("beacon_glow", id);
            }
        }
    }
    // Each vessel's masthead light (M23), and a bow light on the box ships.
    let ships = vessel_lights(world);
    for (i, &at) in ships.iter().enumerate() {
        lamp(d, at, t.ship_radius, t.ship_color, "ship_light", i as u32);
    }
    if world.port.floodlights() {
        let view = Rect::new(world.camera_x(), world.camera_y(), layout::SCREEN_W, layout::SCREEN_H);
        for (i, foot) in masts(world).into_iter().enumerate() {
            let head = foot - vec2(0.0, 13.0);
            // Only the masts whose light reaches the view.
            let r = t.flood_radius;
            if head.x + r < view.x || head.x - r > view.right() || head.y + r < view.y || head.y - r > view.bottom() {
                continue;
            }
            lamp(d, head, r, t.flood_color, "flood", i as u32);
        }
    }
    // The lamps themselves, drawn after the layer so they burn at full
    // brightness once the light has gone far enough to show them.
    if dark > 0.25 {
        // Lit windows, a warm pane each with its brighter middle.
        for (i, w) in crate::life::windows(world).into_iter().enumerate() {
            d.rect(w, pal::VEST).tag("window", i as u32);
            d.rect(Rect::new(w.x + 1.0, w.y + 1.0, w.w - 1.0, w.h - 1.0), pal::YELLOW).tag("window", i as u32);
        }
        for (i, at) in ships.into_iter().enumerate() {
            d.rect(Rect::new(at.x.round() - 1.0, at.y.round() - 1.0, 2.0, 2.0), t.ship_color).tag("ship_lamp", i as u32);
        }
    }
}
