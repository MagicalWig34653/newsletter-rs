-- Card 52DE217A: how much of the statistics a person gets, `simple` or `detailed`. Everyone who exists keeps what
-- they see today; the program writes `simple` for people newly added in the administration or by the assistant.
ALTER TABLE users ADD COLUMN statistics_level VARCHAR(8) NOT NULL DEFAULT 'detailed';
