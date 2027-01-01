"""Part of audit_kanji_readings.py: _main_part_18, extracted without behavior change (uwuwu#3493)."""


def _main_part_18(alive_kun_backup, alive_on_backup, change, new_kun, new_on):
    if not new_on and not new_kun and (alive_on_backup or alive_kun_backup):
        new_on = alive_on_backup
        new_kun = alive_kun_backup
        change["readings_restored"] = len(new_on) + len(new_kun)
    final_readings_count = len(new_on) + len(new_kun)
    return (final_readings_count, new_kun, new_on)
