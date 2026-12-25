// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small symmetric systems, for the least-squares fit: Cholesky over the envelope. Of each row
//! only what follows its first entry is stored, so the fit's matrix, a band with a few full
//! rows at the end, costs little.

pub(crate) struct Normal {
    /// Row by row, the lower half from each row's first column on.
    cells: Vec<f64>,
    rows: Vec<Row>,
}

#[derive(Clone, Copy)]
struct Row {
    /// The first column that isn't zero.
    first: usize,
    /// Where it is in the cells.
    at: usize,
}

impl Normal {
    /// `first`: of each row, the first column that will have an entry.
    pub(crate) fn new(first: impl Iterator<Item = usize>) -> Normal {
        let mut at = 0;
        let rows: Vec<Row> = first
            .enumerate()
            .map(|(row, first)| {
                let first = first.min(row);
                let this = Row { first, at };
                at += row + 1 - first;
                this
            })
            .collect();
        Normal {
            cells: vec![0.0; at],
            rows,
        }
    }

    /// Adds to the entry at `row` and `column` (either way round), which must be in the
    /// envelope.
    pub(crate) fn add(&mut self, row: usize, column: usize, value: f64) {
        let (row, column) = (row.max(column), row.min(column));
        let Row { first, at } = self.rows[row];
        debug_assert!(column >= first, "({row}, {column}) is outside the envelope");
        self.cells[at + column - first] += value;
    }

    /// Takes the matrix apart into `L·Lᵀ`; `None` if it isn't positive definite.
    pub(crate) fn factor(mut self) -> Option<Factor> {
        for (row, &Row { first, at }) in self.rows.iter().enumerate() {
            let (before, line) = self.cells.split_at_mut(at);
            let line = &mut line[..=row - first];
            for column in first..row {
                let above = self.rows[column];
                let above_line = &before[above.at..=above.at + column - above.first];
                let from = first.max(above.first);
                let dot: f64 = line[from - first..column - first]
                    .iter()
                    .zip(&above_line[from - above.first..])
                    .map(|(a, b)| a * b)
                    .sum();
                line[column - first] =
                    (line[column - first] - dot) / above_line[column - above.first];
            }
            let (own, known) = line.split_last_mut()?;
            let rest = *own - known.iter().map(|x| x * x).sum::<f64>();
            if rest <= 0.0 || !rest.is_finite() {
                return None;
            }
            *own = rest.sqrt();
        }
        Some(Factor(self))
    }
}

pub(crate) struct Factor(Normal);

impl Factor {
    /// Row `row` before the diagonal with its first column, and the diagonal.
    fn row(&self, row: usize) -> (usize, &[f64], f64) {
        let Row { first, at } = self.0.rows[row];
        let end = at + row - first;
        (first, &self.0.cells[at..end], self.0.cells[end])
    }

    /// `L⁻¹·right`.
    fn forward(&self, right: &mut [f64]) {
        for row in 0..right.len() {
            let (first, line, own) = self.row(row);
            let known: f64 = line.iter().zip(&right[first..]).map(|(l, x)| l * x).sum();
            right[row] = (right[row] - known) / own;
        }
    }

    pub(crate) fn solve(&self, mut right: Vec<f64>) -> Vec<f64> {
        self.forward(&mut right);
        for row in (0..right.len()).rev() {
            let (first, line, own) = self.row(row);
            let value = right[row] / own;
            right[row] = value;
            for (x, l) in right[first..].iter_mut().zip(line) {
                *x -= l * value;
            }
        }
        right
    }

    /// The inverse's entry on the diagonal: the variance of unknown `index`.
    pub(crate) fn variance(&self, index: usize) -> f64 {
        let mut unit = vec![0.0; self.0.rows.len()];
        unit[index] = 1.0;
        self.forward(&mut unit);
        unit.iter().map(|x| x * x).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_and_gives_the_variance() {
        // A band with a full last row: [[4,1,0,1],[1,5,0,2],[0,0,3,1],[1,2,1,6]].
        let mut normal = Normal::new([0, 0, 2, 0].into_iter());
        let cells = [
            (0, 0, 4.0),
            (1, 0, 1.0),
            (1, 1, 5.0),
            (2, 2, 3.0),
            (0, 3, 1.0),
            (3, 1, 2.0),
            (3, 2, 1.0),
            (3, 3, 6.0),
        ];
        for (row, column, value) in cells {
            normal.add(row, column, value);
        }
        let factor = normal.factor().unwrap();
        let x = factor.solve(vec![10.0, 19.0, 13.0, 32.0]);
        for (x, expected) in x.iter().zip([1.0, 2.0, 3.0, 4.0]) {
            assert!((x - expected).abs() < 1e-12, "{x}");
        }
        let column = factor.solve(vec![0.0, 0.0, 1.0, 0.0]);
        assert!((factor.variance(2) - column[2]).abs() < 1e-12);
    }

    #[test]
    fn refuses_what_has_no_answer() {
        let mut normal = Normal::new([0, 0].into_iter());
        normal.add(0, 0, 1.0);
        normal.add(1, 0, 1.0);
        normal.add(1, 1, 1.0);
        assert!(normal.factor().is_none());
    }
}
