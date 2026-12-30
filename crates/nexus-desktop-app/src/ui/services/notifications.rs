//! Notification system for the desktop application.
//!
//! Discrete toast-style notifications for instrument load events,
//! library changes, errors, and other important messages.
//! Non-modal and non-blocking.

use crate::ui::theme::Theme;
use egui::Ui;
use std::time::Instant;

/// Severity level of a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationSeverity {
    Info,
    Success,
    Warning,
    Error,
}

/// A single notification message.
#[derive(Debug, Clone)]
pub struct Notification {
    pub id: u64,
    pub title: String,
    pub message: Option<String>,
    pub severity: NotificationSeverity,
    pub timestamp: Instant,
    pub duration_secs: f32,
    pub dismissed: bool,
}

static NEXT_NOTIFICATION_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Notification {
    pub fn info(title: impl Into<String>) -> Self {
        Self {
            id: NEXT_NOTIFICATION_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            title: title.into(),
            message: None,
            severity: NotificationSeverity::Info,
            timestamp: Instant::now(),
            duration_secs: 5.0,
            dismissed: false,
        }
    }

    pub fn success(title: impl Into<String>) -> Self {
        Self {
            id: NEXT_NOTIFICATION_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            title: title.into(),
            message: None,
            severity: NotificationSeverity::Success,
            timestamp: Instant::now(),
            duration_secs: 4.0,
            dismissed: false,
        }
    }

    pub fn warning(title: impl Into<String>) -> Self {
        Self {
            id: NEXT_NOTIFICATION_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            title: title.into(),
            message: None,
            severity: NotificationSeverity::Warning,
            timestamp: Instant::now(),
            duration_secs: 6.0,
            dismissed: false,
        }
    }

    pub fn error(title: impl Into<String>) -> Self {
        Self {
            id: NEXT_NOTIFICATION_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            title: title.into(),
            message: None,
            severity: NotificationSeverity::Error,
            timestamp: Instant::now(),
            duration_secs: 8.0,
            dismissed: false,
        }
    }

    /// Check if the notification has expired.
    pub fn is_expired(&self) -> bool {
        !self.dismissed && self.timestamp.elapsed().as_secs_f32() > self.duration_secs
    }

    /// Get the color for this severity.
    pub fn color(&self, theme: &Theme) -> egui::Color32 {
        match self.severity {
            NotificationSeverity::Info => theme.accent,
            NotificationSeverity::Success => theme.success,
            NotificationSeverity::Warning => theme.warning,
            NotificationSeverity::Error => theme.error,
        }
    }
}

/// Manager for notifications.
pub struct NotificationManager {
    pub notifications: Vec<Notification>,
    pub max_visible: usize,
}

impl Default for NotificationManager {
    fn default() -> Self {
        Self::new()
    }
}

impl NotificationManager {
    pub fn new() -> Self {
        Self {
            notifications: Vec::new(),
            max_visible: 5,
        }
    }

    /// Add a new notification.
    pub fn add(&mut self, notification: Notification) {
        self.notifications.push(notification);
        // Sort by timestamp, newest first
        self.notifications
            .sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        // Trim to max visible
        self.notifications.truncate(self.max_visible);
    }

    /// Add an info notification.
    pub fn info(&mut self, title: impl Into<String>) {
        self.add(Notification::info(title));
    }

    /// Add a success notification.
    pub fn success(&mut self, title: impl Into<String>) {
        self.add(Notification::success(title));
    }

    /// Add a warning notification.
    pub fn warning(&mut self, title: impl Into<String>) {
        self.add(Notification::warning(title));
    }

    /// Add an error notification.
    pub fn error(&mut self, title: impl Into<String>) {
        self.add(Notification::error(title));
    }

    /// Dismiss a notification by ID.
    pub fn dismiss(&mut self, id: u64) {
        if let Some(n) = self.notifications.iter_mut().find(|n| n.id == id) {
            n.dismissed = true;
        }
    }

    /// Remove expired and dismissed notifications.
    pub fn cleanup(&mut self) {
        self.notifications
            .retain(|n| !n.dismissed && !n.is_expired());
    }

    /// Get active (non-dismissed, non-expired) notifications.
    pub fn active(&self) -> Vec<&Notification> {
        self.notifications
            .iter()
            .filter(|n| !n.dismissed && !n.is_expired())
            .collect()
    }

    /// Render all active notifications.
    pub fn show(&mut self, ui: &mut Ui, theme: &Theme) {
        self.cleanup();

        let active: Vec<&Notification> = self.active();
        let mut to_dismiss: Vec<u64> = Vec::new();

        if active.is_empty() {
            return;
        }

        for notification in active {
            ui.horizontal(|ui| {
                let color = notification.color(theme);
                ui.colored_label(color, "●");
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&notification.title).color(theme.text_primary));
                if let Some(msg) = &notification.message {
                    ui.label(egui::RichText::new(msg).color(theme.text_secondary).small());
                }
                if ui.button("✕").clicked() {
                    to_dismiss.push(notification.id);
                }
            });
            ui.separator();
        }

        for id in to_dismiss {
            self.dismiss(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_create_info() {
        let n = Notification::info("Test info".to_string());
        assert_eq!(n.title, "Test info");
        assert_eq!(n.severity, NotificationSeverity::Info);
        assert!(!n.is_expired());
    }

    #[test]
    fn notification_create_error() {
        let n = Notification::error("Test error".to_string());
        assert_eq!(n.severity, NotificationSeverity::Error);
        assert_eq!(n.color(&Theme::default()), Theme::default().error);
    }

    #[test]
    fn notification_manager_add_and_cleanup() {
        let mut mgr = NotificationManager::new();
        mgr.info("Test 1".to_string());
        mgr.success("Test 2".to_string());
        assert_eq!(mgr.active().len(), 2);

        mgr.cleanup();
        assert_eq!(mgr.active().len(), 2);
    }

    #[test]
    fn notification_manager_dismiss() {
        let mut mgr = NotificationManager::new();
        mgr.info("Test".to_string());
        let id = mgr.active()[0].id;
        mgr.dismiss(id);
        mgr.cleanup();
        assert_eq!(mgr.active().len(), 0);
    }

    #[test]
    fn notification_manager_max_visible() {
        let mut mgr = NotificationManager::new();
        for i in 0..10 {
            mgr.info(format!("Test {}", i));
        }
        assert_eq!(mgr.notifications.len(), 5);
    }
}
