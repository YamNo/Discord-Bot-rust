# VEXORA Web Dashboard (Standalone Next.js App)

**Powered by Nusa Studios** — Default language: **English (`en`)** with live **Indonesian (`id`)** switcher.

## 1. Local Development (Inside Monorepo)
```bash
cp .env.local.example .env.local
pnpm install
pnpm run dev
```
Runs at `http://localhost:3000` pointing to local Rust API (`http://localhost:3001`).

## 2. Separate Public Deployment (Vercel / Netlify / Cloudflare / Docker)
This `frontend/` folder is completely self-contained and has zero Rust build dependencies. You can deploy **just `frontend/`** separately while hosting the Rust Discord Bot + API on your 1 GB RAM / 1 vCPU server!

### Deploy to Vercel (Recommended Free Web Hosting)
1. Import repository to Vercel and set **Root Directory** to `frontend`.
2. Set Environment Variables on Vercel:
   - `NEXT_PUBLIC_API_URL=https://api.yourdomain.com`
   - `NEXT_PUBLIC_WS_URL=wss://api.yourdomain.com/ws`
   - `NEXT_PUBLIC_DISCORD_INVITE=https://discord.com/oauth2/authorize?...`
3. On your Rust Bot+API `.env`, set:
   - `FRONTEND_URL=https://your-site.vercel.app`
   - `CORS_ORIGINS=http://localhost:3000,https://your-site.vercel.app`
   - `DISCORD_REDIRECT_URI=https://api.yourdomain.com/api/auth/callback`

### Deploy via Docker
```bash
docker build \
  --build-arg NEXT_PUBLIC_API_URL=https://api.yourdomain.com \
  --build-arg NEXT_PUBLIC_WS_URL=wss://api.yourdomain.com/ws \
  -t vexora-web .
docker run -p 3000:3000 vexora-web
```
