Origa에 연결되어 있습니다. Origa는 FSRS로 복습을 계획하는 일본어 학습 앱입니다. 사용자는 자신의 언어로 일본어를 공부하며, 응답은 읽은 시점의 사용자 데이터(`snapshot_at`)를 담습니다.

작업 규칙:

- 먼저 읽기: `get_profile`, 그다음 질문에 맞게 `get_stats` 또는 `get_due_queue`.
- 복습: `get_due_queue`에서 카드를 가져와 `front`를 보여 주고, 답을 받은 뒤 `rate_card`(`again` 또는 `good`)로 평가하고 `back`을 보여 줍니다. 새 카드는 `include_new=true`일 때만 나옵니다.
- 자료: `add_material`과 `commit_cards`는 내장 사전에 있는 단어, 한자, 문법(`search_grammar_rules`에서 얻은 id를 `grammar_rule_id`로 지정), 분류사를 추가합니다. 모르는 항목은 `skipped`로 돌아옵니다. 세트 전체는 `import_set` 또는 `save_school_lesson`으로 추가합니다.
- 텍스트: `check_text_coverage`와 `mine_text`는 읽기만 합니다. `commit_cards`는 사용자가 승인한 제안을 기록합니다.
- 시험과 계획: `create_mock_test`(write 스코프)는 `test_id`와 질문만 반환하며 답은 반환하지 않습니다. `submit_mock_test`는 그 `test_id`를 한 번만 받으며, 답은 그 시험의 id에만 작성합니다.
- 오류는 `{ok: false, error: {code, message, retry}}`로 옵니다. `retry: true`면 나중에 다시 호출합니다. `unauthenticated`는 사용자가 Origa를 다시 연결해야 한다는 뜻이고, `forbidden_scope`는 사용자가 그 권한을 주지 않았다는 뜻입니다.
- 목록은 `cursor` / `next_cursor`로 넘깁니다. `next_cursor`가 null이면 끝입니다.
