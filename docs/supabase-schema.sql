-- Aura Island: Optional User-Owned Supabase Cloud Backup Schema
-- Run this once in your Supabase project's SQL Editor.
-- Every user's backup is strictly isolated using Row Level Security (RLS).

CREATE TABLE IF NOT EXISTS public.aura_backups (
  user_id uuid PRIMARY KEY REFERENCES auth.users (id) ON DELETE CASCADE,
  schema_version integer NOT NULL DEFAULT 1,
  payload jsonb NOT NULL,
  updated_at timestamptz NOT NULL DEFAULT now()
);

ALTER TABLE public.aura_backups ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "Users can read own backup" ON public.aura_backups;
CREATE POLICY "Users can read own backup"
  ON public.aura_backups
  FOR SELECT
  USING (auth.uid() = user_id);

DROP POLICY IF EXISTS "Users can insert own backup" ON public.aura_backups;
CREATE POLICY "Users can insert own backup"
  ON public.aura_backups
  FOR INSERT
  WITH CHECK (auth.uid() = user_id);

DROP POLICY IF EXISTS "Users can update own backup" ON public.aura_backups;
CREATE POLICY "Users can update own backup"
  ON public.aura_backups
  FOR UPDATE
  USING (auth.uid() = user_id)
  WITH CHECK (auth.uid() = user_id);

DROP POLICY IF EXISTS "Users can delete own backup" ON public.aura_backups;
CREATE POLICY "Users can delete own backup"
  ON public.aura_backups
  FOR DELETE
  USING (auth.uid() = user_id);
