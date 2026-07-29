# RB1 rollback contract

Rollback and commit rows are authority-closed through `ROLLBACK-COMMIT-POINTS.tsv` and `OPERATION-TRANSACTION-SURFACE.tsv`. The contract records prepare/commit ordering and compensation requirements without implementing a RealVfsAdapter or transport.
