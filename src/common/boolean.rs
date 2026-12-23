//! Boolean expression tree over Solids.
//!
//! `Boolean<'a, S>` は `&Solid` の `+`/`-`/`*` で構築される遅延式ツリー。内部表現は
//! DIMACS-flat DNF (`Vec<i64>` + 0 終端)。エンコーディングと合成規則の詳細は
//! `notes/20260527-boolean演算の刷新.md` を参照。
//!
//! 終端評価は [`Boolean::build`] で単一 Solid、[`Boolean::build_vec`] で全ピース。
//! FFI (`SolidStruct::boolean_build`) を 1 回呼び BOPAlgo_CellsBuilder が全交差を1 パスで計算する。

use crate::common::error::Error;
use crate::traits::SolidStruct;
use std::ops::{Add, Mul, Sub};

#[derive(Clone)]
pub struct Boolean<'a, S: SolidStruct> {
	solids: Vec<&'a S>, // borrowed, so face ids match the caller's and the expression cannot outlive its operands
	clauses: Vec<i64>,  // 0-terminated DNF
}

impl<'a, S: SolidStruct> Boolean<'a, S> {
	/// FFI を呼んで結果が単一 Solid なら返す。複数または 0 個なら `NotOne(n)`。
	pub fn build(self) -> Result<S, Error> {
		let mut v = self.build_vec()?;
		match v.len() {
			1 => Ok(v.pop().unwrap()),
			n => Err(Error::NotOne(n)),
		}
	}

	/// FFI を呼んで全ピースを返す。空式は `NotOne(0)`。
	pub fn build_vec(self) -> Result<Vec<S>, Error> {
		let r = self.reduced();
		if r.clauses.is_empty() && !r.solids.is_empty() {
			return Ok(Vec::new()); // 縮約で ⊥ になった式 (`&a - &a`) は別構築の `&a - &a2` と同じ 0 ピース
		}
		S::boolean_build(r.solids, &r.clauses)
	}

	/// 同じ参照のオペランドを 1 つにまとめ `a*a → a`、`a+a → a`、`a-a → ⊥` と縮約した式を返す。`a.shallow()` は別参照なのでまとめない。
	pub fn reduced(&self) -> Self {
		let mut solids: Vec<&'a S> = Vec::new();
		let mut index = Vec::with_capacity(self.solids.len());
		for &s in &self.solids {
			let p = solids.iter().position(|&u| std::ptr::eq(u, s)).unwrap_or_else(|| {
				solids.push(s);
				solids.len() - 1
			});
			index.push(p as i64 + 1);
		}
		let mut reduced: Vec<Vec<i64>> = Vec::new();
		for clause in self.clauses.split(|&l| l == 0).filter(|c| !c.is_empty()) {
			let mut c: Vec<i64> = Vec::with_capacity(clause.len());
			for &l in clause {
				let l = l.signum() * index[l.unsigned_abs() as usize - 1];
				if !c.contains(&l) {
					c.push(l); // 初出順を保つ: take の先頭が OCCT の探索起点になる
				}
			}
			let contradiction = c.iter().any(|&l| c.contains(&-l));
			if !contradiction && !reduced.contains(&c) {
				reduced.push(c);
			}
		}
		let clauses = reduced.into_iter().flat_map(|c| c.into_iter().chain([0])).collect();
		Boolean { solids, clauses }
	}

	// DNF 上で閉じる合成 (規則は notes/20260527 参照)。
	pub(crate) fn dnf_union(mut a: Self, b: Self) -> Self {
		let shift = a.solids.len() as i64;
		a.solids.extend(b.solids);
		for lit in b.clauses {
			if lit == 0 {
				a.clauses.push(0);
			} else if lit > 0 {
				a.clauses.push(lit + shift);
			} else {
				a.clauses.push(lit - shift);
			}
		}
		a
	}

	pub(crate) fn dnf_intersect(a: Self, b: Self) -> Self {
		let a_clauses: Vec<Vec<i64>> = a.clauses.split(|&l| l == 0).filter(|c| !c.is_empty()).map(|c| c.to_vec()).collect();
		let shift = a.solids.len() as i64;
		let b_clauses: Vec<Vec<i64>> = b.clauses.split(|&l| l == 0).filter(|c| !c.is_empty()).map(|c| c.iter().map(|&l| if l > 0 { l + shift } else { l - shift }).collect()).collect();
		let mut solids = a.solids;
		solids.extend(b.solids);
		let mut clauses = Vec::with_capacity(a_clauses.len() * b_clauses.len() * 4);
		for ca in &a_clauses {
			for cb in &b_clauses {
				clauses.extend_from_slice(ca);
				clauses.extend_from_slice(cb);
				clauses.push(0);
			}
		}
		Boolean { solids, clauses }
	}

	pub(crate) fn dnf_subtract(a: Self, b: Self) -> Self {
		// a ∩ ¬b。¬b = 各 b_clause から lit を 1 つずつ選び否定した AND の全パターン。
		let b_clauses: Vec<Vec<i64>> = b.clauses.split(|&l| l == 0).filter(|c| !c.is_empty()).map(|c| c.to_vec()).collect();
		if b_clauses.is_empty() {
			return a; // b = ⊥ ⇒ ¬b = ⊤ ⇒ a - b = a
		}
		let mut accum: Vec<Vec<i64>> = vec![Vec::new()];
		for clause in &b_clauses {
			let mut next = Vec::with_capacity(accum.len() * clause.len());
			for partial in &accum {
				for &lit in clause {
					let mut combined = partial.clone();
					combined.push(-lit);
					next.push(combined);
				}
			}
			accum = next;
		}
		let mut neg_b_clauses = Vec::new();
		for cl in accum {
			neg_b_clauses.extend(cl);
			neg_b_clauses.push(0);
		}
		let neg_b = Boolean { solids: b.solids, clauses: neg_b_clauses };
		Self::dnf_intersect(a, neg_b)
	}
}

// ==================== TryFrom (終端評価) ====================

impl<'a, S: SolidStruct> TryFrom<Boolean<'a, S>> for Vec<S> {
	type Error = Error;
	fn try_from(b: Boolean<'a, S>) -> Result<Self, Error> {
		b.build_vec()
	}
}

// `From<&S>` が `Boolean` の入口で、演算子は `Boolean` 左辺に集約する。裸の `&Solid` 左辺は orphan rule のため src/lib.rs の impl_solid_boolean_ops! が生成する。

impl<'a, S: SolidStruct> From<&'a S> for Boolean<'a, S> {
	fn from(s: &'a S) -> Self {
		Boolean { solids: vec![s], clauses: vec![1, 0] }
	}
}

macro_rules! boolean_lhs_ops {
	($rhs:ty) => {
		impl<'a, S: SolidStruct> Add<$rhs> for Boolean<'a, S> {
			type Output = Boolean<'a, S>;
			fn add(self, rhs: $rhs) -> Boolean<'a, S> {
				Boolean::dnf_union(self, rhs.into())
			}
		}
		impl<'a, S: SolidStruct> Sub<$rhs> for Boolean<'a, S> {
			type Output = Boolean<'a, S>;
			fn sub(self, rhs: $rhs) -> Boolean<'a, S> {
				Boolean::dnf_subtract(self, rhs.into())
			}
		}
		impl<'a, S: SolidStruct> Mul<$rhs> for Boolean<'a, S> {
			type Output = Boolean<'a, S>;
			fn mul(self, rhs: $rhs) -> Boolean<'a, S> {
				Boolean::dnf_intersect(self, rhs.into())
			}
		}
	};
}
boolean_lhs_ops!(Boolean<'a, S>);
boolean_lhs_ops!(&'a S);

// 空式 = ⊥ は union の単位元で fold の init に使える。intersect では零元になるので `reduce(|a, b| a * b)` を使う。
impl<'a, S: SolidStruct> Default for Boolean<'a, S> {
	fn default() -> Self {
		Boolean { solids: Vec::new(), clauses: Vec::new() }
	}
}
