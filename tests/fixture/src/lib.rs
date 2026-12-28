#![cfg_attr(
    all(doc, not(doctest)),
    doc = rustdoc_typst::typst!("Crate formula: `$sum_(i=1)^n i = (n(n+1))/2$`")
)]

/// A circle with area `$A = pi r^2$`.
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub struct Circle {
    /// The radius `$r in RR^+$`.
    pub radius: f64,
}

#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
impl Circle {
    /// The diameter `$2 dot r$`.
    pub fn diameter(&self) -> f64 {
        2.0 * self.radius
    }
}

/// Shapes.
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub enum Shape {
    /// Angles `$alpha + beta_1$`.
    Triangle,
}

#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub mod series {
    /// Computes `$integral_0^1 x dif x$`.
    pub fn integral() -> f64 {
        0.5
    }
}

/// The exponential series:
///
/// ```typst_render
/// $ f(x) = sum_(k=0)^oo
///     x^k / k! $
/// ```
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub fn exponential() {}

/// | Name | Formula |
/// |------|---------|
/// | Hypotenuse | `$sqrt(a^2 + b^2)$` |
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub fn table() {}

/// Characters with a meaning in Markdown: `$a_1 * [b] * c_2$`.
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub fn markdown_characters() {}

/// ```typst_render
/// $ abs(x) = cases(x "if" x >= 0, -x "else") $
/// ```
///
/// ```typst_render
/// $ M = mat(1, 2; 3, 4) $
/// ```
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub fn cases_and_matrix() {}

/// An ordinary doctest is not changed.
///
/// ```rust
/// let x = 1; // the value $x$ stays as written
/// assert_eq!(x, 1);
/// ```
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst::typst_doc)]
pub fn doctest_example() {}
