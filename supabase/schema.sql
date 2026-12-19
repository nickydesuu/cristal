-- Cristal · tabla de sincronización
-- Ejecuta este archivo una vez en Supabase: SQL Editor → New query → pega todo → Run.
-- Cada cuenta tiene una sola fila con todos sus datos; nadie puede leer ni tocar la de otro.

create table if not exists public.cristal_data (
  user_id    uuid primary key references auth.users (id) on delete cascade,
  doc        jsonb       not null default '{}'::jsonb,
  rev        bigint      not null default 1,
  updated_at timestamptz not null default now()
);

alter table public.cristal_data enable row level security;

drop policy if exists "cristal: leer lo mío"       on public.cristal_data;
drop policy if exists "cristal: crear lo mío"      on public.cristal_data;
drop policy if exists "cristal: actualizar lo mío" on public.cristal_data;
drop policy if exists "cristal: borrar lo mío"     on public.cristal_data;

create policy "cristal: leer lo mío" on public.cristal_data
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "cristal: crear lo mío" on public.cristal_data
  for insert to authenticated with check ((select auth.uid()) = user_id);
create policy "cristal: actualizar lo mío" on public.cristal_data
  for update to authenticated using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);
create policy "cristal: borrar lo mío" on public.cristal_data
  for delete to authenticated using ((select auth.uid()) = user_id);

-- La fecha de la última modificación la pone el servidor.
create or replace function public.cristal_touch() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.updated_at := now();
  return new;
end $$;

drop trigger if exists cristal_touch on public.cristal_data;
create trigger cristal_touch before insert or update on public.cristal_data
  for each row execute function public.cristal_touch();

grant select, insert, update, delete on public.cristal_data to authenticated;
revoke all on public.cristal_data from anon;

