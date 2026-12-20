-- The audit log is filtered by time and person per customer.
ALTER TABLE audit_log
    ADD INDEX audit_log_customer_time (mandant_id, at),
    ADD INDEX audit_log_customer_person (mandant_id, user_id);
