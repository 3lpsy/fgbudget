CREATE TABLE __migrations__ (id INT PRIMARY KEY NOT NULL);

CREATE TABLE accounts
   (id TEXT PRIMARY KEY,
    account_id TEXT,
    name TEXT,
    balance_current INTEGER,
    balance_available INTEGER,
    balance_limit INTEGER,
    mask TEXT,
    official_name TEXT,
    type TEXT,
    subtype TEXT,
    bank TEXT,
    offbudget INTEGER DEFAULT 0,
    closed INTEGER DEFAULT 0,
    tombstone INTEGER DEFAULT 0);

CREATE TABLE banks
 (id TEXT PRIMARY KEY,
  bank_id TEXT,
  name TEXT,
  tombstone INTEGER DEFAULT 0);

CREATE TABLE categories
 (id TEXT PRIMARY KEY,
  name TEXT,
  is_income INTEGER DEFAULT 0,
  cat_group TEXT,
  sort_order REAL,
  tombstone INTEGER DEFAULT 0);

CREATE TABLE category_groups
   (id TEXT PRIMARY KEY,
    name TEXT UNIQUE,
    is_income INTEGER DEFAULT 0,
    sort_order REAL,
    tombstone INTEGER DEFAULT 0);

CREATE TABLE category_mapping
  (id TEXT PRIMARY KEY,
   transferId TEXT);

CREATE TABLE created_budgets (month TEXT PRIMARY KEY);

CREATE TABLE db_version (version TEXT PRIMARY KEY);

CREATE TABLE messages_clock (id INTEGER PRIMARY KEY, clock TEXT);

CREATE TABLE messages_crdt
 (id INTEGER PRIMARY KEY,
  timestamp TEXT NOT NULL UNIQUE,
  dataset TEXT NOT NULL,
  row TEXT NOT NULL,
  column TEXT NOT NULL,
  value BLOB NOT NULL);

CREATE TABLE pending_transactions
  (id TEXT PRIMARY KEY,
   acct INTEGER,
   amount INTEGER,
   description TEXT,
   date TEXT,
   FOREIGN KEY(acct) REFERENCES accounts(id));

CREATE TABLE spreadsheet_cells
 (name TEXT PRIMARY KEY,
  expr TEXT,
  cachedValue TEXT);

CREATE TABLE transactions
  (id TEXT PRIMARY KEY,
   isParent INTEGER DEFAULT 0,
   isChild INTEGER DEFAULT 0,
   acct TEXT,
   category TEXT,
   amount INTEGER,
   description TEXT,
   notes TEXT,
   date INTEGER,
   financial_id TEXT,
   type TEXT,
   location TEXT,
   error TEXT,
   imported_description TEXT,
   starting_balance_flag INTEGER DEFAULT 0,
   transferred_id TEXT,
   sort_order REAL,
   tombstone INTEGER DEFAULT 0);

INSERT INTO db_version (version) VALUES ('0.0.1');

INSERT INTO category_groups (id, name, is_income, sort_order, tombstone) VALUES ('fc3825fd-b982-4b72-b768-5b30844cf832', 'Usual Expenses', 0, 16384, 0);
INSERT INTO category_groups (id, name, is_income, sort_order, tombstone) VALUES ('2E1F5BDB-209B-43F9-AF2C-3CE28E380C00', 'Income', 1, 32768, 0);
INSERT INTO category_groups (id, name, is_income, sort_order, tombstone) VALUES ('a137772f-cf2f-4089-9432-822d2ddc1466', 'Investments and Savings', 0, 32768, 0);

INSERT INTO categories (id, name, is_income, cat_group, sort_order, tombstone) VALUES ('541836f1-e756-4473-a5d0-6c1d3f06c7fa', 'Food', 0, 'fc3825fd-b982-4b72-b768-5b30844cf832', 16384, 0);
INSERT INTO categories (id, name, is_income, cat_group, sort_order, tombstone) VALUES ('af375fd4-d759-46b3-bffe-74a856151d57', 'General', 0, 'fc3825fd-b982-4b72-b768-5b30844cf832', 32768, 0);
INSERT INTO categories (id, name, is_income, cat_group, sort_order, tombstone) VALUES ('d4b0f075-3343-4408-91ed-fae94f74e5bf', 'Bills', 0, 'fc3825fd-b982-4b72-b768-5b30844cf832', 49152, 0);
INSERT INTO categories (id, name, is_income, cat_group, sort_order, tombstone) VALUES ('29ec2c58-8cd3-42fe-9187-7b5dfe0f70a6', 'Bills (Flexible)', 0, 'fc3825fd-b982-4b72-b768-5b30844cf832', 65536, 0);
INSERT INTO categories (id, name, is_income, cat_group, sort_order, tombstone) VALUES ('3c1699a5-522a-435e-86dc-93d900a14f0e', 'Income', 1, '2E1F5BDB-209B-43F9-AF2C-3CE28E380C00', 32768, 0);
INSERT INTO categories (id, name, is_income, cat_group, sort_order, tombstone) VALUES ('506e8d9d-7ed0-4397-84e4-07a9185dc6b2', 'Starting Balances', 1, '2E1F5BDB-209B-43F9-AF2C-3CE28E380C00', 32768, 0);
INSERT INTO categories (id, name, is_income, cat_group, sort_order, tombstone) VALUES ('6bbd8472-25d4-4cee-8a11-5bd9f7e83d61', 'Savings', 0, 'a137772f-cf2f-4089-9432-822d2ddc1466', 32768, 0);

INSERT INTO category_mapping (id, transferId) VALUES ('541836f1-e756-4473-a5d0-6c1d3f06c7fa', '541836f1-e756-4473-a5d0-6c1d3f06c7fa');
INSERT INTO category_mapping (id, transferId) VALUES ('af375fd4-d759-46b3-bffe-74a856151d57', 'af375fd4-d759-46b3-bffe-74a856151d57');
INSERT INTO category_mapping (id, transferId) VALUES ('d4b0f075-3343-4408-91ed-fae94f74e5bf', 'd4b0f075-3343-4408-91ed-fae94f74e5bf');
INSERT INTO category_mapping (id, transferId) VALUES ('29ec2c58-8cd3-42fe-9187-7b5dfe0f70a6', '29ec2c58-8cd3-42fe-9187-7b5dfe0f70a6');
INSERT INTO category_mapping (id, transferId) VALUES ('3c1699a5-522a-435e-86dc-93d900a14f0e', '3c1699a5-522a-435e-86dc-93d900a14f0e');
INSERT INTO category_mapping (id, transferId) VALUES ('506e8d9d-7ed0-4397-84e4-07a9185dc6b2', '506e8d9d-7ed0-4397-84e4-07a9185dc6b2');
INSERT INTO category_mapping (id, transferId) VALUES ('6bbd8472-25d4-4cee-8a11-5bd9f7e83d61', '6bbd8472-25d4-4cee-8a11-5bd9f7e83d61');
