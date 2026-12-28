#![doc = rustdoc_typst_html::typst!("Crate formula: `$sum_(i=1)^n i = (n(n+1))/2$`")]

/// A circle with area `$A = pi r^2$`.
#[rustdoc_typst_html::typst_doc]
pub struct Circle {
    /// The radius `$r in RR^+$`.
    pub radius: f64,
}

#[rustdoc_typst_html::typst_doc]
impl Circle {
    /// The diameter `$2 dot r$`.
    pub fn diameter(&self) -> f64 {
        2.0 * self.radius
    }
}

/// Shapes.
#[rustdoc_typst_html::typst_doc]
pub enum Shape {
    /// Angles `$alpha + beta_1$`.
    Triangle,
}

#[rustdoc_typst_html::typst_doc]
pub mod series {
    /// Computes `$integral_0^1 x dif x$`.
    pub fn integral() -> f64 {
        0.5
    }
}

/// Conditions written out by hand still work.
pub mod explicit {
    #![cfg_attr(
        all(doc, not(doctest)),
        doc = rustdoc_typst_html::typst!("Module formula: `$product_(j=1)^m j$`")
    )]
}

/// The exponential series:
///
/// ```typst_render
/// $ f(x) = sum_(k=0)^oo
///     x^k / k! $
/// ```
#[rustdoc_typst_html::typst_doc]
pub fn exponential() {}

/// | Name | Formula |
/// |------|---------|
/// | Hypotenuse | `$sqrt(a^2 + b^2)$` |
#[rustdoc_typst_html::typst_doc]
pub fn table() {}

/// Characters with a meaning in Markdown: `$a_1 * [b] * c_2$`.
#[rustdoc_typst_html::typst_doc]
pub fn markdown_characters() {}

/// ```typst_render
/// $ abs(x) = cases(x "if" x >= 0, -x "else") $
/// ```
///
/// ```typst_render
/// $ M = mat(1, 2; 3, 4) $
/// ```
#[rustdoc_typst_html::typst_doc]
pub fn cases_and_matrix() {}

/// ```typst_render
/// = Markup
/// - *strong* item
/// #table(columns: 2, [A], [#(6 * 7)])
/// #raw("first\nsecond", block: true)
/// ```
#[rustdoc_typst_html::typst_doc]
pub fn markup() {}

/// ```typst_render
/// #html.frame(circle(radius: 1cm))
/// ```
#[rustdoc_typst_html::typst_doc]
pub fn graphics() {}

/// An ordinary doctest is not changed.
///
/// ```rust
/// let x = 1; // the value $x$ stays as written
/// assert_eq!(x, 1);
/// ```
#[cfg_attr(all(doc, not(doctest)), rustdoc_typst_html::typst_doc)]
pub fn doctest_example() {}
