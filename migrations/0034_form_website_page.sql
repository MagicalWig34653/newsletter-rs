-- An opt-in form may also confirm on a page of the customer's website (way A, PHP library), like the customer
-- default. link_host (own subdomain) and link_page exclude each other; both NULL = the customer's address.
ALTER TABLE optin_ways
  ADD COLUMN link_page VARCHAR(300) NULL;
