-- Card 91DB21BA: the own block list of the built-in check and the public IP lists it looks at. Additive only.
ALTER TABLE signup_guard_settings
  ADD COLUMN blocked_ips VARCHAR(2000) NOT NULL DEFAULT '',
  ADD COLUMN public_lists VARCHAR(100) NOT NULL DEFAULT '';
