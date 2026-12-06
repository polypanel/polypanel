# Database notifications

Database notifications are messages saved for a user. They show under a bell in the panel's top
bar, with a count of the unread ones. The bell opens a panel that lists the notifications, newest
first. Each has an icon, a title, a body, how long ago it came, and buttons or links.

## Setting up

Notifications live in Laravel's `notifications` table. Write its migration and run it:

```sh
cargo run -- polypanel:notifications-table
cargo run -- migrate
```

Then turn the bell on. It needs the panel's [login](panels.md#login-and-users):

```rust
Panel::make()
    .login::<User>()
    .database_notifications()
```

The bell checks for new notifications every 30 seconds while the page is visible. Change that with
`database_notifications_polling(Some(10))`, or check only when a page loads with
`database_notifications_polling(None)`.

### Pushed as they are saved

`.broadcast_notifications()` pushes new notifications to open pages instead: the badge updates and
the notification shows as a toast the moment it is saved, with a link to the list.

```rust
Panel::make()
    .login::<User>()
    .database_notifications()
    .broadcast_notifications()
```

Each signed-in page keeps one server-sent event stream open at `/admin/notifications/stream`. It
needs no other server, such as Reverb or Pusher, and no JavaScript package:

- the stream only reads the signed-in user's own notifications, so nobody receives another
  user's;
- a notification saved in the same process, as a request or a `sync` queue saves it, wakes the
  stream at once; one saved by another process, such as a queue worker or another server, arrives
  within two seconds, when the stream next checks the table;
- an `unread` event carries the badge's count when the stream opens and whenever it changes, for
  instance after reading in another tab; a `notification` event carries each new notification as
  the bell lists it;
- the server ends each stream after five minutes and the page opens a new one;
- while the stream is down, the bell polls as set with `database_notifications_polling`, so a
  proxy that blocks long requests only slows notifications down.

The page reads the stream with `fetch` and an `X-Requested-With: XMLHttpRequest` header, so the
session doesn't remember it as the page that "back" goes to. Send the same header if you read the
stream from your own code.

## Sending a notification

```rust
use polypanel::notifications::{Notification, NotificationAction};

Notification::make()
    .title("Product published")
    .body("Mechanical Keyboard")
    .success()
    .actions([
        NotificationAction::make("view")
            .label("View product")
            .url("/admin/products/1")
            .mark_as_read(),
        NotificationAction::make("storefront").url("/").open_url_in_new_tab(),
    ])
    .send_to(user.id)
    .await?;
```

`send_to` takes the user's key, the `id` of the panel's user table. `send_to_many([..])` sends to
several users. In an action, `context.viewer().id()` is the user who ran it.

| Method | |
| --- | --- |
| `title(text)` | The bold first line |
| `body(text)` | The text under the title; line breaks show |
| `icon(name)`, `color(color)` | A [Heroicon](https://heroicons.com) and its color |
| `success()`, `warning()`, `danger()`, `info()` | An icon and color for the kind of message |
| `actions([..])` | Buttons and links under the body |
| `params([("count", 8)])` | Values for `:name` placeholders, filled in after the title and body are translated |

Titles, bodies, and labels go through the panel's [translations](panels.md#languages), so a
notification saved in English shows in Arabic when its text has a translation. Keep numbers and
names out of the text with `params`, so it still matches its translation:
`.body(":count rows imported.").params([("count", 8)])`.

### Actions

| `NotificationAction` method | |
| --- | --- |
| `make(name)` | An action; its label defaults to the name |
| `label(text)` | The text to show |
| `url(url)` | Where the action goes; a panel URL opens without a full page load |
| `open_url_in_new_tab()` | Open the URL in a new tab |
| `button()` | A button rather than a link |
| `color(color)` | The link's color |
| `mark_as_read()`, `mark_as_unread()` | Change the notification's read state on click |

An action without a URL only changes the read state, such as a "Mark as read" link.

## Reading and clearing

Each notification has buttons to mark it read or unread, and to delete it. The panel's header marks
all of them as read, or clears them all. A user only ever sees and changes their own notifications.

These JSON routes, under the panel's path, are what the bell uses:

| Route | |
| --- | --- |
| `GET /notifications?page=` | 20 notifications at a time, the unread count, and `hasMore` |
| `GET /notifications/unread` | The unread count |
| `POST /notifications/{id}/read`, `POST /notifications/{id}/unread` | Change one's read state |
| `POST /notifications/read-all` | Mark them all as read |
| `DELETE /notifications/{id}`, `DELETE /notifications` | Delete one, or all |

A resource can't use the slug `notifications` in a panel that has them.

## Notifications from your app

A notification made with Laravel's `#[notification]` reaches the bell through PolyPanel's `Database`
channel. The user returns their key as the channel's route:

```rust
use laravel::notification::{self, Receives};
use polypanel::notifications::{Database, Notification, NotificationAction};

impl Receives<Database> for User {
    fn route(&self) -> Option<serde_json::Value> {
        Some(self.id.into())
    }
}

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
            .actions([NotificationAction::make("view").url(self.url.clone()).mark_as_read()])
    }
}

// In a resource's `after_create`, to every staff member:
laravel::notification::to(&staff).send(NewCustomer { name, url }).await?;
```

The same notification can go by mail too, with a `mail` method beside `database`. `queue()` in
place of `send()` saves it from a queue worker.

## The table

PolyPanel saves each notification the way Laravel does: a UUID `id`, `type` set to `polypanel`,
`notifiable_type` set to `users`, the user's key in `notifiable_id`, the notification as JSON in
`data`, and `read_at` once it's read.
