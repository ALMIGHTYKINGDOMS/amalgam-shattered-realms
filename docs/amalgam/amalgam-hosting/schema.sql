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
  currency text not null default 'USD',
  status text not null default 'awaiting_payment',
  pingcore_deployment_id bigint,
  pingcore_server_id bigint,
  payment_status text not null default 'unpaid',
  pingcore_user_id bigint,
  pingcore_order_id text,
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

-- One PingCore customer per Amalgam account. Written by the Worker only.
create table if not exists public.amalgam_customers (
  user_id uuid primary key references auth.users(id) on delete cascade,
  email text,
  pingcore_user_id bigint,
  created_at timestamptz not null default now()
);
alter table public.amalgam_customers enable row level security;
revoke all on public.amalgam_customers from anon, authenticated;
grant all on public.amalgam_customers to service_role;

-- Per-server activity log (who did what and when). Players read their own.
create table if not exists public.amalgam_events (
  id bigserial primary key,
  server_id uuid not null references public.amalgam_servers(id) on delete cascade,
  user_id uuid,
  actor_email text,
  action text not null,
  detail text,
  created_at timestamptz not null default now()
);
alter table public.amalgam_events enable row level security;
revoke all on public.amalgam_events from anon, authenticated;
grant select on public.amalgam_events to authenticated;
grant all on public.amalgam_events to service_role;
drop policy if exists amalgam_events_select_own on public.amalgam_events;
create policy amalgam_events_select_own on public.amalgam_events
  for select to authenticated using (
    exists (select 1 from public.amalgam_servers s where s.id = amalgam_events.server_id and s.user_id = auth.uid())
  );

-- Game purchase records (one row per buyer and product). Written by the Worker only.
-- status: pending (order saved, no money taken), paid (payment confirmed), refunded, cancelled.
-- A paid row is the only thing that unlocks the download. The browser never sets status.
create table if not exists public.amalgam_purchases (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  buyer_email text,
  product_id text not null,
  product_name text,
  status text not null default 'pending' check (status in ('pending', 'paid', 'refunded', 'cancelled')),
  price numeric(10,2) not null,
  currency text not null default 'USD',
  provider text,
  provider_order_id text,
  paid_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists amalgam_purchases_user_idx on public.amalgam_purchases (user_id, created_at desc);
alter table public.amalgam_purchases enable row level security;
revoke all on public.amalgam_purchases from anon, authenticated;
grant select on public.amalgam_purchases to authenticated;
grant all on public.amalgam_purchases to service_role;
drop policy if exists amalgam_purchases_select_own on public.amalgam_purchases;
create policy amalgam_purchases_select_own on public.amalgam_purchases
  for select to authenticated using (auth.uid() = user_id);
