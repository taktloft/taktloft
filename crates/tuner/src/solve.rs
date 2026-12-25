// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Small symmetric systems, for the least-squares fit: Cholesky over the envelope. A row is
//! stored whole but only worked on from its first entry, so the fit's matrix, a band with a
//! few full rows at the end, costs little.

pub(crate) struct Normal {
    size: usize,
    /// Row by row, the lower half.
    cells: Vec<f64>,
    /// Per row the first column that isn't zero.
    first: Vec<usize>,
}

impl Normal {
    pub(crate) fn new(size: usize) -> Normal {
        Normal {
            size,
            cells: vec![0.0; size * size],
            first: (0..size).collect(),
        }
    }

    pub(crate) fn add(&mut self, row: usize, column: usize, value: f64) {
        let (row, column) = (row.max(column), row.min(column));
        self.cells[row * self.size + column] += value;
        self.first[row] = self.first[row].min(column);
    }

    /// Takes the matrix apart into `L·Lᵀ`; `None` if it isn't positive definite.
    pub(crate) fn factor(mut self) -> Option<Factor> {
        for row in 0..self.size {
            for column in self.first[row]..=row {
                let from = self.first[row].max(self.first[column]);
                let (r, c) = (row * self.size, column * self.size);
                let dot: f64 = (from..column)
                    .map(|k| self.cells[r + k] * self.cells[c + k])
                    .sum();
                let rest = self.cells[r + column] - dot;
                self.cells[r + column] = if column < row {
                    rest / self.cells[c + column]
                } else if rest > 0.0 {
                    rest.sqrt()
                } else {
                    return None;
                };
            }
        }
        Some(Factor(self))
    }
}

pub(crate) struct Factor(Normal);

impl Factor {
    /// `L⁻¹·right`.
    fn forward(&self, right: &mut [f64]) {
        let Normal { size, cells, first } = &self.0;
        for row in 0..*size {
            let line = &cells[row * size..=row * size + row];
            let known: f64 = (first[row]..row).map(|k| line[k] * right[k]).sum();
            right[row] = (right[row] - known) / line[row];
        }
    }

    pub(crate) fn solve(&self, mut right: Vec<f64>) -> Vec<f64> {
        self.forward(&mut right);
        let Normal { size, cells, first } = &self.0;
        for row in (0..*size).rev() {
            let line = &cells[row * size..=row * size + row];
            right[row] /= line[row];
            let value = right[row];
            for k in first[row]..row {
                right[k] -= line[k] * value;
            }
        }
        right
    }

    /// The inverse's entry on the diagonal: the variance of unknown `index`.
    pub(crate) fn variance(&self, index: usize) -> f64 {
        let mut unit = vec![0.0; self.0.size];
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
        let mut normal = Normal::new(4);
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
        let mut normal = Normal::new(2);
        normal.add(0, 0, 1.0);
        normal.add(1, 0, 1.0);
        normal.add(1, 1, 1.0);
        assert!(normal.factor().is_none());
    }
}
