// GET /api/mappings/:id/changes[?version=N]: what a community mapping
// changes compared with its controller's official mapping, row by row
// (opendj-mapping's diff), with each changed control's MIDI message so the
// page can mark it on the controller's picture. {official: null} when the
// controller has no official mapping.

import { HttpError, canSee, changes, currentUser, db, findMapping, handle, json, siteFile } from "../_lib.js";

export const onRequestGet = handle(async ({ request, env, params }) => {
  const url = new URL(request.url);
  const m = await findMapping(env, params.id);
  const user = m.status === "published" ? null : await currentUser(request, env);
  if (!canSee(m, user)) throw new HttpError(404, "No such mapping.");
  const v = await db(env)
    .prepare("SELECT file_key, status FROM versions WHERE mapping = ? AND number = ?")
    .bind(m.id, Number(url.searchParams.get("version")) || m.latest)
    .first();
  const viewer = user || (v?.status === "published" ? null : await currentUser(request, env));
  const mine = viewer && (viewer.id === m.author || viewer.role === "maintainer");
  if (!v || (v.status !== "published" && !mine)) throw new HttpError(404, "No such version.");
  const gear = JSON.parse((await siteFile(env, request, "/gear/gear.json")) || "[]");
  const entry = gear.find((g) => g.slug === m.controller && g.official);
  if (!entry) return json({ official: null, changes: [] });
  const [base, obj] = await Promise.all([siteFile(env, request, entry.official), env.MAPPING_FILES?.get(v.file_key)]);
  if (!base || !obj) throw new HttpError(404, "The file is missing.");
  const text = await new Response(obj.body).text();
  const device = JSON.parse(text).device || null;
  const out = await changes(env, request, base, text, device);
  if (!out.ok) throw new HttpError(500, out.error);
  return json(
    { official: entry.official, changes: out.changes },
    200,
    m.status === "published" ? { "cache-control": "public, max-age=3600" } : {},
  );
});
