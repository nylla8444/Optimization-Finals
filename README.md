# System tutorial

**Project name:**

This Windows desktop app uses bisection to approximate roots and find minima or maxima. The plot and iteration table show how the search interval changes.

## Build and run

Install Rust with the Windows MSVC toolchain and the Visual Studio C++ Build Tools. The project was tested with Rust 1.94. From the repository folder, run:

```powershell
cargo test --locked
cargo run --locked
```

For a standalone Windows build, run `cargo build --release --locked` and open `target\release\bisection_studio.exe`.

## Find a root

1. Open **Root finding** and select **Expression**.
2. Enter `x^3 - x^2 - 1`, set the left endpoint to `1`, the right endpoint to `2`, and the tolerance to `0.1`.
3. Click **Find root**. With the default stopping rule, the result is `1.46875` at iteration `4`.

For a continuous function, choose endpoints whose function values have opposite signs. Use **Polynomial** to enter coefficients instead of typing an equation.

## Minimize a function

1. Open **Optimization** and select **Minimize** under **Goal**.
2. Enter `x^4 - 14x^3 + 60x^2 - 70x`, set the endpoints to `0` and `2`, and enter a tolerance of `0.001`.
3. Click **Find optimum**. With the default rule, the minimizer is approximately `0.780762` at iteration `11`.

The solver computes the derivative automatically. Open **Solver** to enter your own derivative or change the stopping rule. For maximization, choose **Maximize** and use an interval where the derivative goes from positive to negative.

## Inspect and export the steps

- Select a table row or use the controls below the plot to see its interval and explanation.
- Open **Convergence** to see the interval width or error against the tolerance. Under the default rule, iteration `0` uses the initial interval and the method stops when `b - a < tolerance`.
- Select **Copy for Excel** to paste the table into a spreadsheet, or **Save CSV** to save a file.
