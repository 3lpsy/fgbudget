# fgbudget-webui-routes

The route table and what wraps every route.

- `Route`: every path of the app. `sitemap::path` writes the paths it reads.
- `Frame`, the layout of all of them: the sign-in gate until the server knows who is here,
  then the transaction sheet's provider and the shell around the page. Before the budget draws
  it reads the budget's locale (`Locale::make_current`, so amounts and word dates follow it)
  and the server's view bounds (`use_views`), and it draws the budget anew when they change.
- `screens.rs`: one thin component per route that hands the path's parts to its page crate.
