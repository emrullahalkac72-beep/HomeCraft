//! Katı cisim mantıksal (boolean) işlemleri: BSP ağacı, özyinelemesiz.

pub type P3 = [f64; 3];

const EPS: f64 = 1e-3;

pub fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: P3) -> f64 {
    dot(a, a).sqrt()
}

/// Dışbükey, düzlemsel yüzey. Köşeler dışarıdan bakınca saat yönünün tersine dizilir.
#[derive(Clone, Debug)]
pub struct Poly {
    pub pts: Vec<P3>,
    pub color: [u8; 3],
}

#[derive(Clone, Copy)]
struct Plane {
    n: P3,
    w: f64,
}

impl Plane {
    fn of(p: &[P3]) -> Option<Plane> {
        // Newell: eşdoğrusal köşelere dayanıklı normal.
        let mut n = [0.0; 3];
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        let l = len(n);
        (l > 1e-9).then(|| {
            let n = mul(n, 1.0 / l);
            Plane { n, w: dot(n, p[0]) }
        })
    }
    fn flip(&mut self) {
        self.n = mul(self.n, -1.0);
        self.w = -self.w;
    }
}

#[derive(Clone)]
struct Face {
    poly: Poly,
    plane: Plane,
}

impl Face {
    fn flip(&mut self) {
        self.poly.pts.reverse();
        self.plane.flip();
    }
}

fn split(plane: &Plane, face: Face, co_front: &mut Vec<Face>, co_back: &mut Vec<Face>, front: &mut Vec<Face>, back: &mut Vec<Face>) {
    const FRONT: u8 = 1;
    const BACK: u8 = 2;
    let mut kind = 0u8;
    let types: Vec<u8> = face
        .poly
        .pts
        .iter()
        .map(|p| {
            let t = dot(plane.n, *p) - plane.w;
            let k = if t < -EPS {
                BACK
            } else if t > EPS {
                FRONT
            } else {
                0
            };
            kind |= k;
            k
        })
        .collect();
    match kind {
        0 => {
            if dot(plane.n, face.plane.n) > 0.0 {
                co_front.push(face)
            } else {
                co_back.push(face)
            }
        }
        FRONT => front.push(face),
        BACK => back.push(face),
        _ => {
            let (mut f, mut b) = (Vec::new(), Vec::new());
            let n = face.poly.pts.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let (ti, tj) = (types[i], types[j]);
                let (vi, vj) = (face.poly.pts[i], face.poly.pts[j]);
                if ti != BACK {
                    f.push(vi);
                }
                if ti != FRONT {
                    b.push(vi);
                }
                if (ti | tj) == 3 {
                    let t = (plane.w - dot(plane.n, vi)) / dot(plane.n, sub(vj, vi));
                    let v = add(vi, mul(sub(vj, vi), t));
                    f.push(v);
                    b.push(v);
                }
            }
            for (pts, out) in [(f, front), (b, back)] {
                if pts.len() >= 3 {
                    out.push(Face { poly: Poly { pts, color: face.poly.color }, plane: face.plane });
                }
            }
        }
    }
}

#[derive(Default)]
struct Node {
    plane: Option<Plane>,
    front: Option<usize>,
    back: Option<usize>,
    faces: Vec<Face>,
}

struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    fn new(faces: Vec<Face>) -> Tree {
        let mut t = Tree { nodes: vec![Node::default()] };
        t.build(faces);
        t
    }

    fn build(&mut self, faces: Vec<Face>) {
        let mut work = vec![(0usize, faces)];
        while let Some((i, mut list)) = work.pop() {
            if list.is_empty() {
                continue;
            }
            let plane = match self.nodes[i].plane {
                Some(p) => p,
                None => {
                    // Ortadaki yüzeyi seçmek ağacın zincire dönüşmesini azaltır.
                    let p = list[list.len() / 2].plane;
                    self.nodes[i].plane = Some(p);
                    p
                }
            };
            let (mut front, mut back) = (Vec::new(), Vec::new());
            let (mut cf, mut cb) = (Vec::new(), Vec::new());
            for f in list.drain(..) {
                split(&plane, f, &mut cf, &mut cb, &mut front, &mut back);
            }
            self.nodes[i].faces.append(&mut cf);
            self.nodes[i].faces.append(&mut cb);
            if !front.is_empty() {
                let c = match self.nodes[i].front {
                    Some(c) => c,
                    None => {
                        self.nodes.push(Node::default());
                        let c = self.nodes.len() - 1;
                        self.nodes[i].front = Some(c);
                        c
                    }
                };
                work.push((c, front));
            }
            if !back.is_empty() {
                let c = match self.nodes[i].back {
                    Some(c) => c,
                    None => {
                        self.nodes.push(Node::default());
                        let c = self.nodes.len() - 1;
                        self.nodes[i].back = Some(c);
                        c
                    }
                };
                work.push((c, back));
            }
        }
    }

    fn invert(&mut self) {
        for n in &mut self.nodes {
            n.faces.iter_mut().for_each(Face::flip);
            if let Some(p) = &mut n.plane {
                p.flip();
            }
            std::mem::swap(&mut n.front, &mut n.back);
        }
    }

    /// Verilen yüzeylerin bu katının içinde kalan parçalarını atar.
    fn clip(&self, faces: Vec<Face>) -> Vec<Face> {
        let mut out = Vec::new();
        let mut work = vec![(0usize, faces)];
        while let Some((i, list)) = work.pop() {
            let node = &self.nodes[i];
            let Some(plane) = node.plane else {
                out.extend(list);
                continue;
            };
            let (mut front, mut back) = (Vec::new(), Vec::new());
            let (mut cf, mut cb) = (Vec::new(), Vec::new());
            for f in list {
                split(&plane, f, &mut cf, &mut cb, &mut front, &mut back);
            }
            front.append(&mut cf);
            back.append(&mut cb);
            match node.front {
                Some(c) => work.push((c, front)),
                None => out.append(&mut front),
            }
            if let Some(c) = node.back {
                work.push((c, back));
            }
        }
        out
    }

    fn clip_to(&mut self, other: &Tree) {
        for n in &mut self.nodes {
            n.faces = other.clip(std::mem::take(&mut n.faces));
        }
    }

    fn all(&self) -> Vec<Face> {
        self.nodes.iter().flat_map(|n| n.faces.iter().cloned()).collect()
    }
}

fn faces(polys: &[Poly]) -> Vec<Face> {
    polys.iter().filter_map(|p| Plane::of(&p.pts).map(|plane| Face { poly: p.clone(), plane })).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Union,
    Difference,
    Intersection,
}

pub fn combine(op: Op, a: &[Poly], b: &[Poly]) -> Vec<Poly> {
    if a.is_empty() {
        return if op == Op::Union { b.to_vec() } else { Vec::new() };
    }
    if b.is_empty() {
        return if op == Op::Intersection { Vec::new() } else { a.to_vec() };
    }
    let mut a = Tree::new(faces(a));
    let mut b = Tree::new(faces(b));
    match op {
        Op::Union => {
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            a.build(b.all());
        }
        Op::Difference => {
            a.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            b.invert();
            b.clip_to(&a);
            b.invert();
            a.build(b.all());
            a.invert();
        }
        Op::Intersection => {
            a.invert();
            b.clip_to(&a);
            b.invert();
            a.clip_to(&b);
            b.clip_to(&a);
            a.build(b.all());
            a.invert();
        }
    }
    a.all().into_iter().map(|f| f.poly).collect()
}
