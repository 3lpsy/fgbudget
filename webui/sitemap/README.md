# fgbudget-webui-sitemap

Where everything lives. Pure: no Dioxus, so links, the router and the tests agree by construction.

- `path`: every address as a constant, and `path::account(id)`, `path::recurring(id)`,
  `path::mail(id)`.
- `Place`: the destinations the navigation names, with their labels, the phone's five tabs,
  the desktop sidebar's order and which tab stays lit for a page behind More.
  `is_listed` leaves Recurring and Received Mail out while the server has them off, as its
  `Offered` says.
