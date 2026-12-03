//! physics: what is not read by the package reader yet (parse/kinds/kernel_packages_physics.rs).

use super::kinds::Structure::{self, *};
use super::{structure, Command, Package};

const fn f(names: &'static [&'static str], args: &'static str, s: Structure) -> Command {
    structure(Package::Physics, names, args, s)
}

const QQ: Structure = Wrapper {
    open: "\\quad\\text{",
    close: "}\\quad",
};

pub const COMMANDS: &[Command] = &[
    // the matrix shorthands: a real tabular parse of the argument in its environment
    f(
        &["pmqty"],
        "",
        Wrapper {
            open: "\\begin{pmatrix}",
            close: "\\end{pmatrix}",
        },
    ),
    f(
        &["Pmqty"],
        "",
        Wrapper {
            open: "\\left\\lgroup\\begin{matrix}",
            close: "\\end{matrix}\\right\\rgroup",
        },
    ),
    f(
        &["bmqty"],
        "",
        Wrapper {
            open: "\\begin{bmatrix}",
            close: "\\end{bmatrix}",
        },
    ),
    f(
        &["vmqty"],
        "",
        Wrapper {
            open: "\\begin{vmatrix}",
            close: "\\end{vmatrix}",
        },
    ),
    f(
        &["matrixquantity"],
        "",
        Wrapper {
            open: "\\begin{matrix}",
            close: "\\end{matrix}",
        },
    ),
    f(
        &["mqty"],
        "",
        Wrapper {
            open: "\\begin{matrix}",
            close: "\\end{matrix}",
        },
    ),
    f(
        &["matrixdeterminant"],
        "",
        Wrapper {
            open: "\\begin{vmatrix}",
            close: "\\end{vmatrix}",
        },
    ),
    f(
        &["mdet"],
        "",
        Wrapper {
            open: "\\begin{vmatrix}",
            close: "\\end{vmatrix}",
        },
    ),
    f(
        &["spmqty"],
        "",
        Wrapper {
            open: "\\left(\\begin{smallmatrix}",
            close: "\\end{smallmatrix}\\right)",
        },
    ),
    f(
        &["sPmqty"],
        "",
        Wrapper {
            open: "\\left\\lgroup\\begin{smallmatrix}",
            close: "\\end{smallmatrix}\\right\\rgroup",
        },
    ),
    f(
        &["sbmqty"],
        "",
        Wrapper {
            open: "\\left[\\begin{smallmatrix}",
            close: "\\end{smallmatrix}\\right]",
        },
    ),
    f(
        &["svmqty"],
        "",
        Wrapper {
            open: "\\left\\lvert\\begin{smallmatrix}",
            close: "\\end{smallmatrix}\\right\\rvert",
        },
    ),
    f(
        &["smallmatrixquantity"],
        "",
        Wrapper {
            open: "\\begin{smallmatrix}",
            close: "\\end{smallmatrix}",
        },
    ),
    f(
        &["smqty"],
        "",
        Wrapper {
            open: "\\begin{smallmatrix}",
            close: "\\end{smallmatrix}",
        },
    ),
    f(
        &["smallmatrixdeterminant"],
        "",
        Wrapper {
            open: "\\left\\lvert\\begin{smallmatrix}",
            close: "\\end{smallmatrix}\\right\\rvert",
        },
    ),
    f(
        &["smdet"],
        "",
        Wrapper {
            open: "\\left\\lvert\\begin{smallmatrix}",
            close: "\\end{smallmatrix}\\right\\rvert",
        },
    ),
    // a text argument between quads
    f(&["qq"], "", QQ),
    f(&["qqtext"], "", QQ),
];
