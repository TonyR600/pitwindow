//! Kleine Vektor-/Quaternion-Mathematik im OpenXR-Koordinatensystem
//! (rechtshaendig: x rechts, y oben, -z nach vorne).

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Vec3 { x, y, z }
    }
    pub fn from_array(a: [f32; 3]) -> Self {
        Vec3::new(a[0], a[1], a[2])
    }
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    pub fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    pub fn scale(self, s: f32) -> Vec3 {
        Vec3::new(self.x * s, self.y * s, self.z * s)
    }
    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
    pub fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
}

/// Wo trifft der Blick (Kopfposition, Kopfdrehung; geradeaus = -z) die Ebene
/// einer Maske? Liefert den Punkt in Metern auf der Ebene (x rechts, y oben,
/// relativ zum Mittelpunkt) und die Entfernung vom Kopf.
pub fn gaze_on_plane(head_pos: Vec3, head_rot: Quat, center: [f32; 3], rotation_deg: [f32; 3]) -> Option<([f32; 2], f32)> {
    let dir = head_rot.rotate(Vec3::new(0.0, 0.0, -1.0));
    let (right, up, normal) = mask_axes(rotation_deg);
    let c = Vec3::from_array(center);
    let denom = dir.dot(normal);
    if denom.abs() < 1e-4 {
        return None;
    }
    let t = c.sub(head_pos).dot(normal) / denom;
    if !(0.02..=10.0).contains(&t) {
        return None;
    }
    let hit = head_pos.add(dir.scale(t)).sub(c);
    Some(([hit.dot(right), hit.dot(up)], t))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Default for Quat {
    fn default() -> Self {
        Quat::IDENTITY
    }
}

impl Quat {
    pub const IDENTITY: Quat = Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    pub fn from_axis_angle(axis: Vec3, radians: f32) -> Quat {
        let (s, c) = (radians * 0.5).sin_cos();
        let len = axis.length().max(1e-9);
        Quat {
            x: axis.x / len * s,
            y: axis.y / len * s,
            z: axis.z / len * s,
            w: c,
        }
    }

    /// Hamilton-Produkt: erst `o`, dann `self` anwenden.
    pub fn mul(self, o: Quat) -> Quat {
        Quat {
            w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
            x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
        }
    }

    pub fn normalize(self) -> Quat {
        let n = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if n < 1e-9 {
            return Quat::IDENTITY;
        }
        Quat { x: self.x / n, y: self.y / n, z: self.z / n, w: self.w / n }
    }

    pub fn rotate(self, v: Vec3) -> Vec3 {
        let q = Vec3::new(self.x, self.y, self.z);
        let t = q.cross(v).scale(2.0);
        v.add(t.scale(self.w)).add(q.cross(t))
    }

    /// Gieren (um y), Neigen (um x), Rollen (um z), in Grad.
    /// Reihenfolge: q = Gieren * Neigen * Rollen.
    pub fn from_euler_deg(rot: [f32; 3]) -> Quat {
        let yaw = Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), rot[0].to_radians());
        let pitch = Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), rot[1].to_radians());
        let roll = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), rot[2].to_radians());
        yaw.mul(pitch).mul(roll).normalize()
    }
}

/// Gieren und Neigen (Grad) aus einer Blickrichtung.
pub fn yaw_pitch_from_forward(f: Vec3) -> (f32, f32) {
    let len = f.length().max(1e-9);
    let f = f.scale(1.0 / len);
    let pitch = f.y.clamp(-1.0, 1.0).asin();
    let yaw = (-f.x).atan2(-f.z);
    (yaw.to_degrees(), pitch.to_degrees())
}

/// Position und Drehung fuer eine Maske, die `distance` Meter vor dem Kopf
/// schwebt und zum Kopf zeigt (ohne Rollen).
pub fn place_in_front(head_pos: Vec3, head_rot: Quat, distance: f32) -> ([f32; 3], [f32; 3]) {
    let forward = head_rot.rotate(Vec3::new(0.0, 0.0, -1.0));
    let pos = head_pos.add(forward.scale(distance));
    let (yaw, pitch) = yaw_pitch_from_forward(forward);
    (pos.to_array(), [yaw, pitch, 0.0])
}

/// Achsen einer Maske: rechts, oben und die Flaechennormale (zeigt zum Betrachter).
pub fn mask_axes(rotation_deg: [f32; 3]) -> (Vec3, Vec3, Vec3) {
    let q = Quat::from_euler_deg(rotation_deg);
    (
        q.rotate(Vec3::new(1.0, 0.0, 0.0)),
        q.rotate(Vec3::new(0.0, 1.0, 0.0)),
        q.rotate(Vec3::new(0.0, 0.0, 1.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4 && (a.z - b.z).abs() < 1e-4
    }

    #[test]
    fn yaw_left_turns_forward_left() {
        let q = Quat::from_euler_deg([90.0, 0.0, 0.0]);
        let f = q.rotate(Vec3::new(0.0, 0.0, -1.0));
        assert!(close(f, Vec3::new(-1.0, 0.0, 0.0)), "{f:?}");
    }

    #[test]
    fn pitch_up_looks_up() {
        let q = Quat::from_euler_deg([0.0, 30.0, 0.0]);
        let f = q.rotate(Vec3::new(0.0, 0.0, -1.0));
        assert!(f.y > 0.49 && f.y < 0.51, "{f:?}");
    }

    #[test]
    fn euler_roundtrip_through_forward() {
        for (yaw, pitch) in [(0.0, 0.0), (35.0, -20.0), (-120.0, 10.0), (170.0, 45.0)] {
            let q = Quat::from_euler_deg([yaw, pitch, 0.0]);
            let f = q.rotate(Vec3::new(0.0, 0.0, -1.0));
            let (y2, p2) = yaw_pitch_from_forward(f);
            assert!((y2 - yaw).abs() < 1e-3 && (p2 - pitch).abs() < 1e-3, "{yaw} {pitch} -> {y2} {p2}");
        }
    }

    #[test]
    fn placed_mask_faces_head() {
        let head = Vec3::new(0.2, 1.1, 0.3);
        let rot = Quat::from_euler_deg([25.0, -15.0, 0.0]);
        let (pos, r) = place_in_front(head, rot, 0.5);
        let pos = Vec3::from_array(pos);
        assert!((Vec3::new(pos.x - head.x, pos.y - head.y, pos.z - head.z).length() - 0.5).abs() < 1e-4);
        // Normale der Maske zeigt zurueck zum Kopf.
        let (_, _, normal) = mask_axes(r);
        let to_head = Vec3::new(head.x - pos.x, head.y - pos.y, head.z - pos.z).scale(2.0);
        assert!(close(normal, to_head), "{normal:?} vs {to_head:?}");
    }

    #[test]
    fn gaze_hits_plane_where_looked() {
        // Maske 0.5 m vor dem Kopf, Blick 10 cm nach rechts und 5 cm nach oben gedreht.
        let head = Vec3::new(0.0, 1.0, 0.0);
        let center = [0.0, 1.0, -0.5];
        let target = Vec3::new(0.10, 1.05, -0.5);
        let f = target.sub(head);
        let (yaw, pitch) = yaw_pitch_from_forward(f);
        let rot = Quat::from_euler_deg([yaw, pitch, 0.0]);
        let (p, t) = gaze_on_plane(head, rot, center, [0.0, 0.0, 0.0]).unwrap();
        assert!((p[0] - 0.10).abs() < 1e-4 && (p[1] - 0.05).abs() < 1e-4, "{p:?}");
        assert!((t - f.length()).abs() < 1e-4);
        // Wegschauen: kein Treffer.
        let back = Quat::from_euler_deg([180.0, 0.0, 0.0]);
        assert!(gaze_on_plane(head, back, center, [0.0, 0.0, 0.0]).is_none());
    }
}
