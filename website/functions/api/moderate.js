// The maintainers' queue for the mapping directory.
// GET /api/moderate: versions with scripts waiting for review, and open
//   reports.
// POST /api/moderate {action, kind, id[, version]}:
//   approve (mapping + version): publishes a reviewed version;
//   hide / restore (mapping or comment);
//   resolve (flag): closes a report.

import { HttpError, body, db, handle, json, now, requireMaintainer } from "./mappings/_lib.js";

export const onRequestGet = handle(async ({ request, env }) => {
  await requireMaintainer(request, env);
  const d = db(env);
  const [review, flags] = await Promise.all([
    d
      .prepare(
        `SELECT m.id, m.name, m.controller_name, v.number, v.scripts, v.created, u.login
         FROM versions v JOIN mappings m ON m.id = v.mapping LEFT JOIN users u ON u.id = m.author
         WHERE v.status = 'review' AND m.status IN ('review', 'published') ORDER BY v.created`,
      )
      .all(),
    d
      .prepare(
        `SELECT f.id, f.kind, f.target, f.reason, f.created, u.login,
           (SELECT COUNT(*) FROM flags g WHERE g.kind = f.kind AND g.target = f.target AND g.resolved = 0) AS reports
         FROM flags f LEFT JOIN users u ON u.id = f.user WHERE f.resolved = 0 ORDER BY f.created`,
      )
      .all(),
  ]);
  return json({
    review: review.results.map((r) => ({ ...r, scripts: JSON.parse(r.scripts) })),
    flags: flags.results,
  });
});

export const onRequestPost = handle(async ({ request, env }) => {
  await requireMaintainer(request, env);
  const { action, kind, id, version } = await body(request);
  const d = db(env);
  const t = now();
  const target = Number(id) || 0;
  if (action === "approve" && kind === "mapping") {
    const v = await d
      .prepare("SELECT number FROM versions WHERE mapping = ? AND number = ? AND status = 'review'")
      .bind(target, Number(version) || 0)
      .first();
    if (!v) throw new HttpError(404, "Nothing waiting there.");
    await d.batch([
      d.prepare("UPDATE versions SET status = 'published' WHERE mapping = ? AND number = ?").bind(target, v.number),
      d
        .prepare(
          `UPDATE mappings SET latest = MAX(latest, ?), has_script = 1, updated = ?,
             status = CASE status WHEN 'review' THEN 'published' ELSE status END
           WHERE id = ?`,
        )
        .bind(v.number, t, target),
    ]);
    return json({ approved: true });
  }
  if ((action === "hide" || action === "restore") && (kind === "mapping" || kind === "comment")) {
    const sql =
      kind === "mapping"
        ? action === "hide"
          ? "UPDATE mappings SET status = 'hidden', updated = ? WHERE id = ?"
          : `UPDATE mappings SET updated = ?, status = CASE WHEN latest > 0 THEN 'published' ELSE 'review' END
             WHERE id = ? AND status = 'hidden'`
        : `UPDATE comments SET hidden = ${action === "hide" ? 1 : 0} WHERE id = ?`;
    await d
      .prepare(sql)
      .bind(...(kind === "mapping" ? [t, target] : [target]))
      .run();
    if (action === "hide") {
      await d.prepare("UPDATE flags SET resolved = 1 WHERE kind = ? AND target = ?").bind(kind, target).run();
    }
    return json({ done: action });
  }
  if (action === "resolve" && kind === "flag") {
    const f = await d.prepare("SELECT kind, target FROM flags WHERE id = ?").bind(target).first();
    if (!f) throw new HttpError(404, "No such report.");
    await d.prepare("UPDATE flags SET resolved = 1 WHERE kind = ? AND target = ?").bind(f.kind, f.target).run();
    return json({ done: "resolve" });
  }
  throw new HttpError(400, "Unknown moderation action.");
});
