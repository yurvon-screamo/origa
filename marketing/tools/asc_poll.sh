#!/bin/bash
# Poll ASC ONE_TIME_SNAPSHOT instances; extract Discovery reports when ready
LOG=~/origa/marketing/tools/asc_poll.log
PY=/home/yurvon/vllm-xpu/bin/python
for i in $(seq 1 48); do
  echo "=== poll $i $(date)" >> $LOG
  OUT=$($PY ~/origa/marketing/tools/asc_analytics.py b70ef738-8aa7-47ce-8aec-b00b6694b123 Discovery ~/origa/marketing/asc-analytics 2>&1 | grep -cE "saved")
  echo "csvs saved: $OUT" >> $LOG
  [ "$OUT" -ge "2" ] && echo "DONE" >> $LOG && break
  sleep 1800
done
