//! RBAC v0.2.0: owner / hr / manager / supervisor / employee.
//!
//! Role lama tetap dibaca agar data production tidak perlu dimigrasi
//! paksa: `admin` = owner, `atasan` = supervisor, `karyawan` =
//! employee. Nilai role tersimpan tidak diubah diam-diam; handler
//! memakai helper di sini, bukan membandingkan string mentah.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Employee,
    Supervisor,
    Manager,
    Hr,
    Owner,
}

impl Role {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "owner" | "admin" => Self::Owner,
            "hr" | "hrd" | "human_resources" => Self::Hr,
            "manager" | "manajer" => Self::Manager,
            "supervisor" | "atasan" => Self::Supervisor,
            _ => Self::Employee,
        }
    }

    /// Nama kanonik v0.2.0 untuk dikirim ke klien (`role_canonical`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Hr => "hr",
            Self::Manager => "manager",
            Self::Supervisor => "supervisor",
            Self::Employee => "employee",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Hr => "HR",
            Self::Manager => "Manager",
            Self::Supervisor => "Supervisor",
            Self::Employee => "Karyawan",
        }
    }

    pub fn level(&self) -> i64 {
        match self {
            Self::Owner => 5,
            Self::Hr => 4,
            Self::Manager => 3,
            Self::Supervisor => 2,
            Self::Employee => 1,
        }
    }

    /// Panel/API admin lama: owner (termasuk admin lama) dan HR.
    pub fn is_admin_like(&self) -> bool {
        matches!(self, Self::Owner | Self::Hr)
    }

    /// Boleh memutuskan pengajuan siapa pun (bukan hanya bawahan).
    pub fn can_approve_any(&self) -> bool {
        self.is_admin_like()
    }

    /// Boleh menjadi approver bawahan langsung / divisi.
    pub fn can_approve(&self) -> bool {
        self.level() >= Self::Supervisor.level()
    }

    pub fn can_manage_users(&self) -> bool {
        self.is_admin_like()
    }

    pub fn can_manage_payroll(&self) -> bool {
        self.is_admin_like()
    }

    /// Pengumuman, survei, aset, dokumen perusahaan.
    pub fn can_manage_content(&self) -> bool {
        self.level() >= Self::Manager.level()
    }

    pub fn can_assign_tasks(&self) -> bool {
        self.can_approve()
    }

    pub fn can_view_audit(&self) -> bool {
        self.is_admin_like()
    }

    /// Backup database + operasi sistem: owner saja (admin lama =
    /// owner). HR tidak ikut agar salinan data gaji tidak menyebar.
    pub fn can_operate_system(&self) -> bool {
        matches!(self, Self::Owner)
    }

    pub fn permissions(&self) -> Vec<&'static str> {
        let mut out = vec!["attendance.self", "leave.self", "chat.use", "tasks.self"];
        if self.can_approve() {
            out.extend(["approvals.subordinates", "tasks.assign", "tasks.review"]);
        }
        if self.can_manage_content() {
            // Manager mengumumkan ke divisi/kantornya sendiri saja;
            // kelola penuh pengumuman/survei/aset owner/HR.
            out.extend(["announcements.create_scoped"]);
        }
        if self.is_admin_like() {
            out.extend([
                "approvals.any",
                "users.manage",
                "divisions.manage",
                "payroll.manage",
                "documents.manage",
                "audit.view",
            ]);
        }
        if self.can_operate_system() {
            out.extend([
                "system.backup",
                "system.queue",
                "system.sessions.revoke_any",
            ]);
        }
        out
    }
}

/// Role yang boleh disimpan lewat API admin (baru + lama).
pub fn is_storable_role(raw: &str) -> bool {
    matches!(
        raw.trim().to_lowercase().as_str(),
        "owner" | "hr" | "manager" | "supervisor" | "employee" | "admin" | "atasan" | "karyawan"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_lama_dipetakan_ke_kanonik() {
        assert_eq!(Role::parse("admin"), Role::Owner);
        assert_eq!(Role::parse("atasan"), Role::Supervisor);
        assert_eq!(Role::parse("karyawan"), Role::Employee);
        assert_eq!(Role::parse("hr"), Role::Hr);
        assert_eq!(Role::parse("manager"), Role::Manager);
        assert_eq!(Role::parse("aneh"), Role::Employee);
    }

    #[test]
    fn hierarki_dan_izin() {
        assert!(Role::Owner.can_operate_system());
        assert!(!Role::Hr.can_operate_system());
        assert!(Role::Hr.can_manage_payroll());
        assert!(Role::Manager.can_manage_content());
        assert!(!Role::Manager.can_approve_any());
        assert!(Role::Supervisor.can_assign_tasks());
        assert!(!Role::Employee.can_approve());
        assert!(Role::Owner.level() > Role::Hr.level());
        assert!(is_storable_role("supervisor"));
        assert!(!is_storable_role("superuser"));
    }
}
