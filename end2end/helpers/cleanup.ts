import { listAllTestUsers, deleteTestUserWithRetry } from "../fixtures/admin";
import { getTrailBaseUrl } from "../config";
import { fetchWithTimeout } from "./http";

const CLEANUP_BATCH_SIZE = 20;

function failureReason(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export async function cleanupOrphanedAccountsWithToken(
  prefix: string,
  token: string,
  csrfToken: string,
): Promise<void> {
  const orphanedUsers = await listAllTestUsers(token, csrfToken);

  if (orphanedUsers.length === 0) {
    console.log(`[${prefix}] ✓ No orphaned accounts found`);
  } else {
    console.log(
      `[${prefix}] Found ${orphanedUsers.length} orphaned accounts, deleting...`,
    );

    let succeeded = 0;
    const failures: string[] = [];

    for (let i = 0; i < orphanedUsers.length; i += CLEANUP_BATCH_SIZE) {
      const batch = orphanedUsers.slice(i, i + CLEANUP_BATCH_SIZE);
      const results = await Promise.allSettled(
        batch.map((user) =>
          deleteTestUserWithRetry(token, csrfToken, user.id, user.email),
        ),
      );
      succeeded += results.filter((r) => r.status === "fulfilled").length;
      results.forEach((result, index) => {
        if (result.status === "rejected") {
          failures.push(
            `${batch[index].email}: ${failureReason(result.reason)}`,
          );
        }
      });
    }

    if (failures.length > 0) {
      throw new Error(
        `[${prefix}] ${failures.length} of ${orphanedUsers.length} orphaned accounts were not deleted: ${failures.join("; ")}`,
      );
    }

    console.log(`[${prefix}] ✓ Cleanup complete: ${succeeded} deleted`);
  }

  await cleanupOrphanedUserRecords(prefix, token, csrfToken);
}

async function orphanedUserRecordCount(
  prefix: string,
  token: string,
  csrfToken: string,
): Promise<number> {
  const countResponse = await fetchWithTimeout(
    `${getTrailBaseUrl()}/api/_admin/query`,
    {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${token}`,
        "csrf-token": csrfToken,
      },
      body: JSON.stringify({
        query: "SELECT COUNT(*) as cnt FROM user WHERE email LIKE 'e2e-%'",
      }),
    },
    10000,
  );

  if (!countResponse.ok) {
    throw new Error(
      `[${prefix}] failed to count orphaned user records: ${countResponse.status}`,
    );
  }

  const countData = (await countResponse.json()) as {
    rows: [[{ Integer: number }]];
  };
  return countData.rows?.[0]?.[0]?.Integer ?? 0;
}

async function cleanupOrphanedUserRecords(
  prefix: string,
  token: string,
  csrfToken: string,
): Promise<void> {
  const count = await orphanedUserRecordCount(prefix, token, csrfToken);

  if (count === 0) {
    console.log(`[${prefix}] ✓ No orphaned user records found`);
    return;
  }

  console.log(`[${prefix}] Found ${count} orphaned user records, deleting...`);

  const deleteResponse = await fetchWithTimeout(
    `${getTrailBaseUrl()}/api/_admin/query`,
    {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${token}`,
        "csrf-token": csrfToken,
      },
      body: JSON.stringify({
        query: "DELETE FROM user WHERE email LIKE 'e2e-%'",
      }),
    },
    30000,
  );

  if (!deleteResponse.ok) {
    throw new Error(
      `[${prefix}] failed to delete ${count} orphaned user records: ${deleteResponse.status}`,
    );
  }

  const remaining = await orphanedUserRecordCount(prefix, token, csrfToken);
  if (remaining > 0) {
    throw new Error(
      `[${prefix}] ${remaining} of ${count} orphaned user records were not deleted`,
    );
  }

  console.log(`[${prefix}] ✓ Deleted ${count} orphaned user records`);
}
