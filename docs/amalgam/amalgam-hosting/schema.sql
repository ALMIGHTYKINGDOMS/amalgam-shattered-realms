-- Amalgam hosting tables (already applied to Supabase project zpmxxokungnfoxzhkvbj).
create table if not exists public.amalgam_servers (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  owner_email text,
  name text not null,
  plan_id text not null,
  memory_mb integer not null,
  cpu_millicores integer not null,
  max_players integer not null,
  location_id integer not null,
  location_name text,
  hourly_usd numeric(10,4) not null,
  monthly_usd numeric(10,2) not null,
  status text not null default 'awaiting_payment',
  pingcore_deployment_id bigint,
  pingcore_server_id bigint,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

alter table public.amalgam_servers enable row level security;
revoke all on public.amalgam_servers from anon, authenticated;
grant select on public.amalgam_servers to authenticated;
grant all on public.amalgam_servers to service_role;
drop policy if exists amalgam_servers_select_own on public.amalgam_servers;
create policy amalgam_servers_select_own on public.amalgam_servers
  for select to authenticated using (auth.uid() = user_id);
