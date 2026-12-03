//! Wire-bonded IC package: one lead, one bond pad and one gold wire, each placed 128 times with `shallow`, so the STEP file stores three small definitions instead of 384 bodies.

use cadrum::{Boundary, DVec3, Edge, Error, Frame, SceneOption, Solid, Step, Tessellation, WriteAssembly};
use std::f64::consts::FRAC_PI_2;

const PER_SIDE: usize = 32;
const PITCH: f64 = 0.16;
const DIE_TOP: f64 = 0.45;
const LEAD_TOP: f64 = 0.15;

/// One gold wire on the +X side: a ball on the die pad, a loop, and a stitch on the lead.
fn wire() -> Result<Solid, Error> {
	let radius = 0.03;
	let ball = DVec3::new(2.85, 0.0, DIE_TOP + 0.02);
	let stitch = DVec3::new(4.15, 0.0, LEAD_TOP + radius);
	// Straight up off the ball, over the top of the loop, then a shallow landing on the lead.
	let spine = Edge::bspline(&[ball, DVec3::new(2.9, 0.0, 0.68), DVec3::new(3.2, 0.0, 0.78), DVec3::new(3.75, 0.0, 0.55), stitch], Boundary::Clamped { start: DVec3::Z, end: DVec3::new(1.0, 0.0, -0.4) })?;
	let profile = Edge::circle(radius, DVec3::Z)?.translate(ball);
	let loop_ = Solid::sweep(&[profile], &[spine], Frame::Up(DVec3::Y))?;
	let ball = Solid::cylinder(0.05, DVec3::Z * 0.03).translate(ball - DVec3::Z * 0.02);
	Ok((&loop_ + &ball).build()?.color("#d4af37"))
}

fn main() -> Result<(), Error> {
	let example_name = std::path::Path::new(file!()).file_stem().unwrap().to_str().unwrap();

	// ── Bodies that appear once ──────────────────────────────────────────
	let paddle = Solid::cube(DVec3::new(-3.5, -3.5, 0.0), DVec3::new(3.5, 3.5, LEAD_TOP)).color("#b87333");
	let die = Solid::cube(DVec3::new(-3.0, -3.0, LEAD_TOP), DVec3::new(3.0, 3.0, DIE_TOP)).color("#2b2b33");

	// ── Definitions, modelled once on the +X side ────────────────────────
	let lead = Solid::cube(DVec3::new(3.9, -0.045, 0.0), DVec3::new(5.4, 0.045, LEAD_TOP)).color("#b87333");
	let pad = Solid::cube(DVec3::new(2.78, -0.065, DIE_TOP), DVec3::new(2.92, 0.065, DIE_TOP + 0.005)).color("#c0c0c0");
	let wire = wire()?;

	// ── Instances: slide along the side, then turn to each of the four sides ─
	// `shallow` shares the geometry and translate/rotate keep it shared, so every
	// placement costs one transform instead of a copy of the body.
	let placements: Vec<(f64, f64)> = (0..4).flat_map(|side| (0..PER_SIDE).map(move |i| ((i as f64 - (PER_SIDE - 1) as f64 / 2.0) * PITCH, side as f64 * FRAC_PI_2))).collect();
	let place = |proto: &Solid| -> Vec<Solid> { placements.iter().map(|&(offset, angle)| proto.shallow().translate(DVec3::Y * offset).rotate_z(angle)).collect() };

	let solids: Vec<Solid> = [paddle, die].into_iter().chain(place(&lead)).chain(place(&pad)).chain(place(&wire)).collect();

	// The same solids twice: every body spelled out, and each shared body written once and placed.
	Solid::write_step(&solids, &mut std::fs::File::create(format!("{example_name}.flat.step")).unwrap(), Step { assembly: WriteAssembly::Off, ..Default::default() })?;
	Solid::write_step(&solids, &mut std::fs::File::create(format!("{example_name}.asem.step")).unwrap(), Step { assembly: WriteAssembly::Auto, ..Default::default() })?;

	// An absolute deflection: the default is relative to each edge, far too fine for 128 thin wires.
	let mesh = Solid::mesh(&solids, Tessellation { deflection_linear: 0.02, deflection_angular: 1.2, relative_linear: false })?;
	let scene = mesh.scene(SceneOption { hidden_edges: false, ..Default::default() });
	scene.write_svg(&mut std::fs::File::create(format!("{example_name}.svg")).unwrap())?;
	scene.write_png([1280, 960], &mut std::fs::File::create(format!("{example_name}.png")).unwrap())?;
	mesh.write_gltf_binary(&mut std::fs::File::create(format!("{example_name}.glb")).unwrap())?;

	println!("wrote {example_name}.flat.step / {example_name}.asem.step / {example_name}.svg / {example_name}.png");
	Ok(())
}
