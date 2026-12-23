#' Print Maxent Model Results
#'
#' Prints a summary of Maxent model performance metrics to the console,
#' replicating the style of the \pkg{dismo} package's MaxEnt output. The report
#' includes sample counts, training (and optionally test) evaluation
#' statistics, and a ranked variable-contributions table.
#'
#' @param species Character: species name.
#' @param eval_result Named list returned by [maxent_evaluate()] (training
#'   predictions vs background).
#' @param contributions_df A `data.frame` with columns `name` and
#'   `contribution` (from [maxent_percent_contribution()]).
#' @param perm_imp_df A `data.frame` with columns `name` and
#'   `permutation_importance` (from [maxent_permutation_importance()]).
#' @param n_presence Integer: number of training presence records.
#' @param n_background Integer: number of background records.
#' @param test_eval_result Named list returned by [maxent_evaluate()] for test
#'   data, or `NULL` (default).
#' @param n_test Integer: number of test presence records (default `0L`).
#' @param fit_result Named list returned by [maxent_fit()] or `NULL`. Used to
#'   report regularized training gain and entropy.
#' @return Invisibly returns a named list with all reported metrics.
#' @export
#' @examples
#' eval_res <- maxent_evaluate(c(0.8, 0.9, 0.7), c(0.1, 0.2, 0.3, 0.4))
#' contrib <- data.frame(name = c("bio1", "bio12"), contribution = c(70, 30))
#' perm_imp <- data.frame(name = c("bio1", "bio12"), permutation_importance = c(65, 35))
#' maxent_print_results(
#'   species = "Sp1",
#'   eval_result = eval_res,
#'   contributions_df = contrib,
#'   perm_imp_df = perm_imp,
#'   n_presence = 3L,
#'   n_background = 4L
#' )
maxent_print_results <- function(species,
                                 eval_result,
                                 contributions_df,
                                 perm_imp_df,
                                 n_presence,
                                 n_background,
                                 test_eval_result = NULL,
                                 n_test = 0L,
                                 fit_result = NULL) {
  cat("class         : MaxEnt\n")
  cat(sprintf("species       : %s\n", species))

  cat(sprintf("n presence    : %d\n", as.integer(n_presence)))
  cat(sprintf("n background  : %d\n", as.integer(n_background)))
  if (as.integer(n_test) > 0L) {
    cat(sprintf("n test        : %d\n", as.integer(n_test)))
  }

  cat("\nTraining statistics\n")
  if (!is.null(eval_result$auc)) {
    cat(sprintf("  AUC             : %.4f\n", eval_result$auc))
  }
  gain_val <- if (!is.null(fit_result$gain)) {
    fit_result$gain
  } else if (!is.null(fit_result$loss)) {
    fit_result$loss
  } else {
    NULL
  }
  if (!is.null(gain_val)) {
    cat(sprintf("  Gain            : %.4f\n", gain_val))
  }
  entropy_val <- if (!is.null(fit_result$entropy)) fit_result$entropy else NULL
  if (!is.null(entropy_val)) {
    cat(sprintf("  Entropy         : %.4f\n", entropy_val))
  }

  if (!is.null(test_eval_result) && !is.null(test_eval_result$auc)) {
    cat("\nTest statistics\n")
    cat(sprintf("  AUC             : %.4f\n", test_eval_result$auc))
  }

  if (!is.null(contributions_df) && nrow(contributions_df) > 0 &&
      !is.null(perm_imp_df) && nrow(perm_imp_df) > 0) {
    merged <- merge(contributions_df, perm_imp_df, by = "name", all = TRUE)
    merged[is.na(merged)] <- 0
    merged <- merged[order(merged$contribution, decreasing = TRUE), ]

    cat("\nVariable contributions\n")
    cat(sprintf(
      "  %-20s  %s  %s\n",
      "Variable",
      "Contribution (%)",
      "Permutation importance (%)"
    ))
    for (i in seq_len(nrow(merged))) {
      cat(sprintf(
        "  %-20s  %16.1f  %25.1f\n",
        merged$name[i],
        merged$contribution[i],
        merged$permutation_importance[i]
      ))
    }
  }
  cat("\n")

  invisible(list(
    species = species,
    n_presence = as.integer(n_presence),
    n_background = as.integer(n_background),
    n_test = as.integer(n_test),
    training_auc = eval_result$auc,
    test_auc = if (!is.null(test_eval_result)) test_eval_result$auc else NULL,
    gain = gain_val,
    entropy = fit_result$entropy,
    contributions = contributions_df,
    perm_importance = perm_imp_df
  ))
}
