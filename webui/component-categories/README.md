# fgbudget-webui-component-categories

The sheets that manage categories and groups, shared by `/categories`, `/categories/:id` and
`/categories/groups/:id`.

- `NewCategorySheet`: name, expense or income, and the group. `NewGroupSheet`: a name.
- `CategoryEditSheet`: rename, move to another group of its kind, hide or show, and delete.
  A delete names the category that takes the transactions and says how many move; with a
  target it is a merge and the button says so.
- `GroupEditSheet`: rename, hide or show, and delete. A group whose categories have
  transactions is deleted only with a category to take them. The income group is only renamed.
- `GroupGoalSheet`: the budget's one savings goal, set on a group.

A declared row (one the server's configuration lists) carries a line beside each change
saying it is kept until the configuration changes that value, and one before a delete: the
row stays deleted until the person who runs the server restores it. `words.rs` holds what is
said.

A name that reads as the Uncategorized row (`Uncategorized` or `Uncategorised`, any case) is
refused as it is typed, with the reason under the field and the button off, before the server
would refuse it. A row an Actual client already named so keeps the name.
