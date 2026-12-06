//! The app's own notifications. They reach the panel's bell through PolyPanel's database channel.

use laravel::notification;
use polypanel::notifications::{Database, Notification, NotificationAction};

use crate::models::User;

/// A customer was added: staff get a notification with a link to them.
pub struct NewCustomer {
    pub name: String,
    pub url: String,
}

#[notification]
impl NewCustomer {
    #[via(Database)]
    fn database(&self, _user: &User) -> Notification {
        Notification::make()
            .title("New customer")
            .body(self.name.clone())
            .icon("user-plus")
            .color("info")
            .actions([
                NotificationAction::make("view")
                    .label("View customer")
                    .url(self.url.clone())
                    .mark_as_read(),
                NotificationAction::make("read").label("Mark as read").mark_as_read(),
            ])
    }
}
