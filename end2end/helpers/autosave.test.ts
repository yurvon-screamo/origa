import assert from "node:assert/strict";
import { test } from "node:test";
import { AUTOSAVE_SAVED_RE } from "./autosave.ts";

test("the saved state matches in every locale", () => {
  for (const saved of ["Saved", "Сохранено", "Đã lưu", "저장됨"]) {
    assert.match(saved, AUTOSAVE_SAVED_RE);
  }
});

test("the saving state never matches", () => {
  // profile.autosave_saving in the four locales. A wait that returns on
  // "Saving..." lets the next page read the field before it is durable.
  for (const saving of [
    "Saving...",
    "Сохраняем...",
    "Đang lưu...",
    "저장 중...",
  ]) {
    assert.doesNotMatch(saving, AUTOSAVE_SAVED_RE);
  }
});

test("the error state never matches", () => {
  for (const error of [
    "Save error",
    "Ошибка сохранения",
    "Lỗi lưu",
    "저장 오류",
  ]) {
    assert.doesNotMatch(error, AUTOSAVE_SAVED_RE);
  }
});
