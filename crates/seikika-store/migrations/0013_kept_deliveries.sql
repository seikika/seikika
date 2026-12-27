-- What was sent outside the portal stays on record when the sender withdraws the notification, or the
-- hourly limits would forget it. An earlier release checks a message again before it sends it, so it
-- runs without the constraint too. Dropping one locks both tables, so look before doing it.
DO $$ BEGIN
  IF EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'notification_deliveries_id_fkey'
             AND conrelid = 'seikika.notification_deliveries'::regclass) THEN
    ALTER TABLE seikika.notification_deliveries DROP CONSTRAINT notification_deliveries_id_fkey;
  END IF;
END $$;
