WITH checks AS (
  SELECT region, state, sandbox, typeof(booked) t, length(booked) len, min(booked), max(booked), count(*), sum(gross-refunded<800) below, sum(typeof(gross)<>'integer' or typeof(refunded)<>'integer') nonint FROM sales WHERE region='TR' GROUP BY 1,2,3,4,5
), totals AS (
  WITH s AS (SELECT store, gross-refunded net FROM sales WHERE region='TR' AND booked>='2026-02-01' AND booked<'2026-03-01' AND state='captured' AND sandbox=0 AND gross-refunded>=800), p AS (SELECT store, count(*) c, sum(net-(net*163/10000+12)) payout FROM s GROUP BY store) SELECT store, c, payout, sum(payout) OVER() allStores FROM p ORDER BY payout DESC, store LIMIT 1
)
SELECT totals.*, checks.* FROM totals CROSS JOIN checks;
