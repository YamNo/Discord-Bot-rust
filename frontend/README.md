# VEXORA Web Dashboard (`vxora.my.id`)

**Powered by Nusa Studios** — Default language: **English (`en`)** with live **Indonesian (`id`)** switcher.

## 1. Local Development (Inside Monorepo)
```bash
cp .env.local.example .env.local
pnpm install
pnpm run dev
```
Runs at `http://localhost:3000` pointing to local Rust API (`http://localhost:3001`).

## 2. Production Deploy on `vxora.my.id` (Vercel + Bot/API Hosting)

### Step A — Deploy Web (`frontend/`) to Vercel
1. Push repository or `frontend/` to GitHub and import project in **Vercel** with **Root Directory = `frontend`**.
2. Set Environment Variables in Vercel Project Settings:
   - `NEXT_PUBLIC_SITE_URL=https://vxora.my.id`
   - `NEXT_PUBLIC_API_URL=https://api.vxora.my.id`
   - `NEXT_PUBLIC_WS_URL=wss://api.vxora.my.id/ws`
   - `NEXT_PUBLIC_DISCORD_INVITE=https://discord.com/oauth2/authorize?client_id=YOUR_APP_ID&permissions=2147568640&scope=bot%20applications.commands`
3. In Vercel -> **Settings -> Domains**, add `vxora.my.id` and `www.vxora.my.id` and point DNS records (`A` / `CNAME`) as shown by Vercel.

### Step B — Point `api.vxora.my.id` to Your Rust Bot + Axum API (`0.0.0.0:3001`)
Use Cloudflare Tunnel (recommended for Pterodactyl/NAT hosting without dedicated port 443) or Caddy/Nginx HTTPS reverse proxy forwarding `https://api.vxora.my.id` -> `http://127.0.0.1:3001`.

### Step C — Backend `.env` on Bot Server
```env
FRONTEND_URL=https://vxora.my.id
CORS_ORIGINS=https://vxora.my.id,https://www.vxora.my.id,http://localhost:3000
DISCORD_REDIRECT_URI=https://api.vxora.my.id/api/auth/callback
SESSION_SECRET=gunakan_random_string_panjang_minimal_32_karakter
```
> When `FRONTEND_URL` / `DISCORD_REDIRECT_URI` starts with `https://`, VEXORA automatically sets cross-domain OAuth2 cookies with `HttpOnly; Secure; SameSite=None`.

### Step D — Discord Developer Portal -> OAuth2 -> Redirects
Add:
- `https://api.vxora.my.id/api/auth/callback`
- (Keep `http://localhost:3001/api/auth/callback` for local dev if needed)
