/// STEP options for `Solid::read_step` and `Solid::write_step`.
///
/// Use `Step::default()` for most files; override individual fields with struct
/// update syntax, e.g. `Step { unit: Unit::Meter, ..Default::default() }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Step {
	/// Used by writing only.
	pub assembly: WriteAssembly,
	/// Unit of cadrum's numbers. Writing attaches the unit and converts no value.
	/// Reading converts the file's values into the unit.
	pub unit: Unit,
}

/// Whether solids are written as one flat shape or as products placed in an
/// assembly. These are OCCT's `write.step.assembly` modes, passed through as is.
///
/// In an assembly, solids made with `shallow` share one geometry definition and
/// differ only in placement. A solid that shares nothing costs about 1.7 KB more
/// than in the flat form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WriteAssembly {
	/// Every solid carries its own geometry in one shape representation.
	Off = 0, // discriminants are OCCT's WriteMode_Assembly
	/// Always an assembly, even for a single solid.
	On = 1,
	/// An assembly when two or more solids are written, flat for a single one.
	#[default]
	Auto = 2,
}

/// Length unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unit {
	Inch = 1, // discriminants are OCCT's UnitsMethods_LengthUnit
	#[default]
	Millimeter = 2,
	Meter = 6,
	Centimeter = 10,
}
