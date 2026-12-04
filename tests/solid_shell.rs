use cadrum::{DVec3, Solid};

#[test]
fn test_shell_cube_reduces_volume() {
	let cube = Solid::cube(DVec3::ZERO, DVec3::splat(10.0));
	let original_volume = cube.volume();

	let open = cube.iter_face().next().unwrap();
	let shelled = cube.shell(-0.5, [open]).expect("shell should succeed");

	assert!(shelled.volume() > 0.0, "shelled solid must have positive volume");
	assert!(shelled.volume() < original_volume, "shelling inward must reduce volume");
}

#[test]
fn test_shell_outward_produces_wall() {
	let cube = Solid::cube(DVec3::ZERO, DVec3::splat(10.0));
	let open = cube.iter_face().next().unwrap();
	// Positive thickness: the wall grows outward and the original solid becomes the cavity.
	let shell = cube.shell(0.5, [open]).expect("shell outward should succeed");
	assert!(shell.volume() > 0.0 && shell.volume() < 1000.0, "outer shell is wall material only, not the original cube");
}

#[test]
fn test_shell_empty_open_faces_inward_seals_cavity() {
	let cube = Solid::cube(DVec3::ZERO, DVec3::splat(10.0));
	// Negative thickness + empty open_faces: a sealed solid with an internal void; wall volume = 10³ − 9³ = 271.
	let sealed = cube.shell(-0.5, std::iter::empty::<&cadrum::Face>()).expect("inward empty-open shell should succeed");
	assert!((sealed.volume() - 271.0).abs() < 1e-3, "inward empty shell volume = 10³ − 9³, got {}", sealed.volume());
}

#[test]
fn test_shell_empty_open_faces_outward_seals_cavity() {
	let cube = Solid::cube(DVec3::ZERO, DVec3::splat(10.0));
	// Positive thickness + empty open_faces, GeomAbs_Arc join: wall volume = 300 (face slabs) + 7.5π (quarter-cylinder edges) + π/6 (sphere-octant corners) ≈ 324.086.
	let sealed = cube.shell(0.5, std::iter::empty::<&cadrum::Face>()).expect("outward empty-open shell should succeed");
	let expected = 300.0 + 7.5 * std::f64::consts::PI + std::f64::consts::PI / 6.0;
	assert!((sealed.volume() - expected).abs() < 1e-3, "outward empty shell volume ≈ {expected:.3}, got {}", sealed.volume());
}
